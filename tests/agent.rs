use std::sync::Arc;
use std::time::Duration;

use bricks::config::Config;
use bricks::engine::Engine;
use bricks::llm::MockProvider;
use bricks::model::{ApprovalStatus, Run, RunStatus, State};
use bricks::{Store, TemplateRegistry, seed};
use tokio::sync::broadcast;

struct Fixture {
    _dir: tempfile::TempDir,
    store: Arc<Store>,
    engine: Arc<Engine>,
}

impl Fixture {
    fn new() -> anyhow::Result<Self> {
        let dir = tempfile::tempdir()?;
        let (store, _) = Store::load_or_init(dir.path())?;
        let registry = TemplateRegistry::builtins()?;
        seed::seed(&store, &registry)?;
        let store = Arc::new(store);
        let (tx, _) = broadcast::channel(32);
        let engine = Arc::new(Engine::new(
            Arc::clone(&store),
            Config::default(),
            Arc::new(MockProvider::new()),
            tx,
        ));
        Ok(Self {
            _dir: dir,
            store,
            engine,
        })
    }

    fn support_run(&self) -> anyhow::Result<String> {
        let state = self.store.snapshot()?;
        let bot = state.bot_by_handle("support").unwrap();
        let channel = state.channel_by_name("support").unwrap();
        let run = self.engine.new_run(
            &bot.id,
            &channel.id,
            None,
            "Triage the support queue and email the summary.",
            None,
            0,
        )?;
        Ok(run.id)
    }

    fn pending_approval_id(&self) -> anyhow::Result<String> {
        let state = self.store.snapshot()?;
        state
            .approvals
            .iter()
            .find(|approval| approval.status == ApprovalStatus::Pending)
            .map(|approval| approval.id.clone())
            .ok_or_else(|| anyhow::anyhow!("no pending approval"))
    }
}

async fn wait_for(fixture: &Fixture, predicate: impl Fn(&State) -> bool) -> anyhow::Result<State> {
    for _ in 0..400 {
        let state = fixture.store.snapshot()?;
        if predicate(&state) {
            return Ok(state);
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    anyhow::bail!("timed out waiting for state")
}

#[tokio::test]
async fn support_run_uses_computer_and_pauses_for_email_approval() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let run_id = fixture.support_run()?;
    fixture.engine.advance_run(&run_id).await?;

    let state = fixture.store.snapshot()?;
    let run = state.run(&run_id).unwrap();
    assert_eq!(run.status, RunStatus::WaitingApproval);
    assert!(run.events.iter().any(|event| event.kind == "policy"));
    assert!(
        run.events
            .iter()
            .any(|event| event.title.contains("computer_write"))
    );

    let support = state.bot_by_handle("support").unwrap();
    let report = fixture
        .store
        .computer_dir(&support.id)
        .join("reports/triage.md");
    assert!(report.exists(), "triage report was not written");
    assert!(state.outbox.is_empty(), "email must wait for approval");

    let approval = fixture.pending_approval_id()?;
    fixture
        .engine
        .resolve_approval(&approval, true, "alex")
        .await?;

    let state = fixture.store.snapshot()?;
    let run = state.run(&run_id).unwrap();
    assert_eq!(run.status, RunStatus::Completed);
    assert_eq!(state.outbox.len(), 1);
    assert!(
        state
            .messages
            .iter()
            .any(|message| message.run_id.as_deref() == Some(run_id.as_str()))
    );
    assert!(
        run.result
            .as_deref()
            .unwrap_or_default()
            .contains("Support triage")
    );
    Ok(())
}

#[tokio::test]
async fn rejected_email_does_not_reach_the_outbox() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let run_id = fixture.support_run()?;
    fixture.engine.advance_run(&run_id).await?;

    let approval = fixture.pending_approval_id()?;
    fixture
        .engine
        .resolve_approval(&approval, false, "alex")
        .await?;

    let state = fixture.store.snapshot()?;
    let run = state.run(&run_id).unwrap();
    assert_eq!(run.status, RunStatus::Completed);
    assert!(state.outbox.is_empty());
    assert!(
        run.result
            .as_deref()
            .unwrap_or_default()
            .contains("rejected")
    );
    Ok(())
}

#[tokio::test]
async fn demo_delegates_to_two_specialists_and_collects_approvals() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    // Seed history already contains completed runs; the demo flow must add
    // exactly its own chief + two specialist runs on top of that baseline.
    let seeded_completed = fixture
        .store
        .snapshot()?
        .runs
        .iter()
        .filter(|run| run.status == RunStatus::Completed)
        .count();
    fixture.engine.start_demo()?;

    let state = wait_for(&fixture, |state| {
        let pending = state
            .approvals
            .iter()
            .filter(|approval| approval.status == ApprovalStatus::Pending)
            .count();
        pending >= 2
            && state.runs.iter().any(|run| {
                state
                    .bot(&run.bot_id)
                    .is_some_and(|bot| bot.handle == "chief")
                    && run.status == RunStatus::Completed
            })
    })
    .await?;

    let chief_run = state
        .runs
        .iter()
        .find(|run| {
            state
                .bot(&run.bot_id)
                .is_some_and(|bot| bot.handle == "chief")
        })
        .unwrap();
    assert!(
        chief_run
            .events
            .iter()
            .any(|event| event.kind == "tool_result")
    );
    assert!(
        chief_run
            .result
            .as_deref()
            .unwrap_or_default()
            .contains("@support")
    );

    let pending = state
        .approvals
        .iter()
        .filter(|approval| approval.status == ApprovalStatus::Pending)
        .map(|approval| approval.id.clone())
        .collect::<Vec<_>>();
    assert_eq!(pending.len(), 2);
    for approval in pending {
        fixture
            .engine
            .resolve_approval(&approval, true, "alex")
            .await?;
    }

    let state = fixture.store.snapshot()?;
    assert_eq!(state.outbox.len(), 2);
    assert_eq!(
        state
            .runs
            .iter()
            .filter(|run| run.status == RunStatus::Completed)
            .count(),
        seeded_completed + 3
    );
    Ok(())
}

#[tokio::test]
async fn completed_run_records_timing_and_steps() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let run_id = fixture.support_run()?;
    fixture.engine.advance_run(&run_id).await?;
    let approval = fixture.pending_approval_id()?;
    fixture
        .engine
        .resolve_approval(&approval, true, "alex")
        .await?;

    let state = fixture.store.snapshot()?;
    let run = state.run(&run_id).unwrap();
    assert_eq!(run.status, RunStatus::Completed);
    assert!(
        run.started_at.is_some(),
        "completed run should record started_at"
    );
    assert!(
        run.finished_at.is_some(),
        "completed run should record finished_at"
    );
    assert!(
        run.duration_ms.is_some(),
        "completed run should record duration_ms"
    );
    assert!(run.steps > 0, "completed run should record steps");

    let started_at = run.started_at.unwrap();
    let finished_at = run.finished_at.unwrap();
    assert!(finished_at >= started_at);
    assert_eq!(
        run.duration_ms,
        Some(
            finished_at
                .signed_duration_since(started_at)
                .num_milliseconds()
                .max(0) as u64
        )
    );
    // The mock provider returns no usage, so accumulation stays at zero
    // instead of inventing counts.
    assert_eq!(run.prompt_tokens, 0);
    assert_eq!(run.completion_tokens, 0);
    Ok(())
}

#[tokio::test]
async fn approval_parked_run_defers_finish_time_until_completion() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let run_id = fixture.support_run()?;
    fixture.engine.advance_run(&run_id).await?;

    let parked_started_at = {
        let state = fixture.store.snapshot()?;
        let run = state.run(&run_id).unwrap();
        assert_eq!(run.status, RunStatus::WaitingApproval);
        assert_eq!(
            run.finished_at, None,
            "a run parked for approval has not finished"
        );
        assert_eq!(run.duration_ms, None);
        run.started_at
            .expect("parked run should keep its start time")
    };

    let approval = fixture.pending_approval_id()?;
    fixture
        .engine
        .resolve_approval(&approval, true, "alex")
        .await?;

    let state = fixture.store.snapshot()?;
    let run = state.run(&run_id).unwrap();
    assert_eq!(run.status, RunStatus::Completed);
    assert_eq!(
        run.started_at,
        Some(parked_started_at),
        "resuming after approval must not restamp the start time"
    );
    assert!(
        run.finished_at.is_some(),
        "completed run should record finished_at"
    );
    assert!(
        run.duration_ms.is_some(),
        "completed run should record duration_ms"
    );
    assert!(run.steps > 0, "completed run should record steps");
    assert!(run.finished_at.unwrap() >= parked_started_at);
    Ok(())
}

#[test]
fn legacy_run_json_without_timing_fields_deserializes_with_defaults() -> anyhow::Result<()> {
    // A run entry as written before the timing and token fields existed.
    let legacy = r#"{
        "id": "run_legacy",
        "bot_id": "bot_support",
        "channel_id": "chan_support",
        "trigger": "Triage the support queue.",
        "created_at": "2026-01-01T00:00:00Z",
        "updated_at": "2026-01-01T00:00:00Z"
    }"#;

    let run: Run = serde_json::from_str(legacy)?;
    assert_eq!(run.started_at, None);
    assert_eq!(run.finished_at, None);
    assert_eq!(run.duration_ms, None);
    assert_eq!(run.prompt_tokens, 0);
    assert_eq!(run.completion_tokens, 0);

    // Unset timing stays out of the stored JSON, while token counts
    // serialize as explicit zeros.
    let serialized = serde_json::to_value(&run)?;
    assert!(serialized.get("started_at").is_none());
    assert!(serialized.get("finished_at").is_none());
    assert!(serialized.get("duration_ms").is_none());
    assert_eq!(serialized.get("prompt_tokens"), Some(&serde_json::json!(0)));
    assert_eq!(
        serialized.get("completion_tokens"),
        Some(&serde_json::json!(0))
    );
    Ok(())
}
