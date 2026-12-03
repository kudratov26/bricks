use std::sync::Arc;
use std::time::Duration;

use bricks::config::Config;
use bricks::engine::Engine;
use bricks::llm::MockProvider;
use bricks::model::{ApprovalStatus, RunStatus, State};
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
        3
    );
    Ok(())
}
