use std::sync::Arc;
use std::time::Duration;

use bricks::config::Config;
use bricks::engine::Engine;
use bricks::llm::MockProvider;
use bricks::model::{Learning, LearningStatus, RunStatus, State, new_id};
use bricks::{Store, TemplateRegistry, seed};
use chrono::Utc;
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

    fn support_channel_id(&self) -> anyhow::Result<String> {
        Ok(self
            .store
            .snapshot()?
            .channel_by_name("support")
            .unwrap()
            .id
            .clone())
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
async fn recorded_run_becomes_a_replayable_workflow() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let run_id = fixture.support_run()?;
    fixture.engine.advance_run(&run_id).await?;

    let workflow = fixture.engine.save_workflow_from_run(
        &run_id,
        "Replay queue triage",
        "Recorded from support",
    )?;
    assert_eq!(workflow.steps.len(), 3, "the pending email is not recorded");
    assert!(
        workflow
            .steps
            .iter()
            .any(|step| step.name == "computer_write")
    );
    assert!(workflow.steps.iter().all(|step| step.name != "email_send"));

    let channel_id = fixture.support_channel_id()?;
    let run = fixture
        .engine
        .start_workflow_run(&workflow.id, &channel_id, None)?;
    let state = wait_for(&fixture, |state| {
        state
            .run(&run.id)
            .is_some_and(|run| run.status == RunStatus::Completed)
    })
    .await?;
    let run = state.run(&run.id).unwrap();
    assert!(run.workflow_id.as_deref() == Some(workflow.id.as_str()));
    assert!(
        run.result
            .as_deref()
            .unwrap_or_default()
            .contains("Workflow completed: 3 tool step(s)")
    );

    let support = state.bot_by_handle("support").unwrap();
    assert!(
        fixture
            .store
            .computer_dir(&support.id)
            .join("reports/triage.md")
            .exists()
    );
    Ok(())
}

#[tokio::test]
async fn routine_starts_an_attributed_run_and_updates_last_run() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let state = fixture.store.snapshot()?;
    let routine = state
        .routines
        .iter()
        .find(|routine| routine.name == "Morning queue sweep")
        .cloned()
        .expect("seeded support routine");

    let run = fixture.engine.start_routine(&routine.id)?;
    let state = wait_for(&fixture, |state| {
        state
            .run(&run.id)
            .is_some_and(|run| run.status == RunStatus::WaitingApproval || run.status.is_terminal())
    })
    .await?;
    let run = state.run(&run.id).unwrap();
    assert!(run.trigger.contains("Routine: Morning queue sweep"));
    let routine = state
        .routines
        .iter()
        .find(|item| item.id == routine.id)
        .unwrap();
    assert!(routine.last_run_at.is_some());
    assert_eq!(run.bot_id, routine.bot_id);
    Ok(())
}

#[tokio::test]
async fn scheduler_starts_only_routines_that_are_due() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    let state = fixture.store.snapshot()?;
    let routine = state
        .routines
        .iter()
        .find(|routine| routine.name == "Morning queue sweep")
        .cloned()
        .expect("seeded support routine");
    fixture.store.update(|state| {
        let routine = state
            .routines
            .iter_mut()
            .find(|item| item.id == routine.id)
            .unwrap();
        routine.enabled = true;
        routine.schedule = "every 1h".to_owned();
        routine.last_run_at = None;
    })?;

    assert_eq!(bricks::scheduler::tick(&fixture.engine)?, 1);
    let state = wait_for(&fixture, |state| {
        state.runs.iter().any(|run| {
            run.trigger.contains("Routine: Morning queue sweep")
                && (run.status == RunStatus::WaitingApproval || run.status.is_terminal())
        })
    })
    .await?;
    let routine = state
        .routines
        .iter()
        .find(|item| item.id == routine.id)
        .unwrap();
    assert!(routine.last_run_at.is_some());

    assert_eq!(
        bricks::scheduler::tick(&fixture.engine)?,
        0,
        "the routine must not run twice inside its interval"
    );
    Ok(())
}

#[tokio::test]
async fn shared_learning_needs_review_before_it_enters_memory() -> anyhow::Result<()> {
    let fixture = Fixture::new()?;
    fixture.engine.start_demo()?;

    let state = wait_for(&fixture, |state| {
        state
            .learnings
            .iter()
            .any(|learning| learning.status == LearningStatus::Pending)
    })
    .await?;
    let learning = state
        .learnings
        .iter()
        .find(|learning| learning.status == LearningStatus::Pending)
        .cloned()
        .unwrap();
    let bot = state.bot(&learning.bot_id).unwrap();
    let before = bot.memory.len();

    fixture.engine.approve_learning(&learning.id, "alex")?;
    let state = fixture.store.snapshot()?;
    let bot = state.bot(&learning.bot_id).unwrap();
    assert_eq!(bot.memory.len(), before + 1);
    assert!(
        bot.memory
            .iter()
            .any(|memory| memory.text == learning.text && memory.shared)
    );

    let rejected = Learning {
        id: new_id("lrn"),
        bot_id: learning.bot_id.clone(),
        text: "Rejected suggestion must not reach memory.".to_owned(),
        source: "test".to_owned(),
        status: LearningStatus::Pending,
        created_at: Utc::now(),
        resolved_at: None,
    };
    let rejected_id = rejected.id.clone();
    fixture
        .store
        .update(|state| state.learnings.push(rejected))?;
    fixture.engine.reject_learning(&rejected_id)?;

    let state = fixture.store.snapshot()?;
    let bot = state.bot(&learning.bot_id).unwrap();
    assert!(
        bot.memory
            .iter()
            .all(|memory| !memory.text.contains("Rejected suggestion"))
    );
    assert_eq!(
        state
            .learnings
            .iter()
            .find(|learning| learning.id == rejected_id)
            .unwrap()
            .status,
        LearningStatus::Rejected
    );
    Ok(())
}
