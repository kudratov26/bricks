use bricks::model::{AuthorKind, RunStatus};
use bricks::{Store, TemplateRegistry, seed};
use chrono::Duration;

#[test]
fn seed_is_idempotent_and_persists() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let registry = TemplateRegistry::builtins()?;
    let (store, is_new) = Store::load_or_init(dir.path())?;
    assert!(is_new);

    let report = seed::seed(&store, &registry)?;
    assert_eq!(report.installed_bots, 4);
    assert_eq!(report.teams, 1);
    assert_eq!(report.channels, 4);
    assert_eq!(report.runs, 2);

    let snapshot = store.snapshot()?;
    assert_eq!(snapshot.bots.len(), 4);
    assert_eq!(snapshot.channels.len(), 4);
    assert!(snapshot.bot_by_handle("support").is_some());
    assert!(snapshot.bot_by_handle("chief").is_some());
    assert!(!snapshot.messages.is_empty());

    // One Operations team owns the seeded channels and template bots.
    assert_eq!(snapshot.teams.len(), 1);
    let operations = &snapshot.teams[0];
    assert_eq!(operations.name, "Operations");
    for channel in &snapshot.channels {
        assert_eq!(
            channel.team_id.as_deref(),
            Some(operations.id.as_str()),
            "#{} must belong to Operations",
            channel.name
        );
        assert!(
            !channel.purpose.is_empty(),
            "#{} needs a purpose",
            channel.name
        );
    }
    for bot in &snapshot.bots {
        assert_eq!(
            bot.team_id.as_deref(),
            Some(operations.id.as_str()),
            "@{} must belong to Operations",
            bot.handle
        );
    }
    let channel_bot_handles = |name: &str| -> Vec<String> {
        let channel = snapshot.channel_by_name(name).unwrap();
        channel
            .bot_ids
            .iter()
            .filter_map(|id| snapshot.bot(id))
            .map(|bot| bot.handle.clone())
            .collect()
    };
    let mut general_handles = channel_bot_handles("general");
    general_handles.sort();
    assert_eq!(general_handles, ["chief", "invoice", "sales", "support"]);
    assert_eq!(channel_bot_handles("support"), ["support", "chief"]);
    assert_eq!(channel_bot_handles("finance"), ["invoice", "chief"]);
    assert_eq!(channel_bot_handles("sales"), ["sales", "chief"]);

    // History is spread over the past couple of days and reads like real
    // work: no demo, seed, or template talk in the conversation text.
    let oldest = snapshot
        .messages
        .iter()
        .map(|message| message.created_at)
        .min()
        .unwrap();
    let newest = snapshot
        .messages
        .iter()
        .map(|message| message.created_at)
        .max()
        .unwrap();
    assert!(
        newest.signed_duration_since(oldest) >= Duration::hours(24),
        "seeded messages should span at least a day of history"
    );
    for message in &snapshot.messages {
        let text = message.text.to_lowercase();
        for word in ["demo", "seed", "template"] {
            assert!(
                !text.contains(word),
                "conversation text must not mention {word:?}: {:?}",
                message.text
            );
        }
    }

    // Seeded runs are completed, timed, traced in order, and linked to the
    // bot reply they produced.
    assert_eq!(snapshot.runs.len(), 2);
    for run in &snapshot.runs {
        assert_eq!(run.status, RunStatus::Completed, "seeded run {}", run.id);
        assert!(run.steps > 0, "seeded run {} needs steps", run.id);
        let started_at = run.started_at.expect("seeded run needs started_at");
        let finished_at = run.finished_at.expect("seeded run needs finished_at");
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
        let seqs = run.events.iter().map(|event| event.seq).collect::<Vec<_>>();
        assert_eq!(seqs, (1..=run.events.len() as u64).collect::<Vec<_>>());
        assert_eq!(run.events.first().unwrap().kind, "context");
        assert!(
            run.events.iter().any(|event| event.kind == "tool_result"),
            "seeded run {} needs a tool result event",
            run.id
        );
        assert_eq!(run.events.last().unwrap().kind, "run_completed");
        for call in &run.tool_calls {
            assert!(
                run.events.iter().any(|event| {
                    event.kind == "tool_result"
                        && event.detail.get("tool") == Some(&serde_json::json!(call.name))
                        && event.detail.get("arguments") == Some(&call.arguments)
                }),
                "seeded run {} tool call {} needs a matching tool_result event",
                run.id,
                call.name
            );
        }
        let reply = snapshot
            .messages
            .iter()
            .find(|message| message.run_id.as_deref() == Some(run.id.as_str()))
            .expect("seeded run needs a linked bot message");
        assert_eq!(reply.author.kind, AuthorKind::Bot);
        assert_eq!(reply.author.id, run.bot_id);
        assert_eq!(reply.channel_id, run.channel_id);
        assert_eq!(reply.thread_id, run.thread_id);
    }

    let support = snapshot.bot_by_handle("support").unwrap();
    let computer = store.computer_dir(&support.id);
    assert!(computer.join("inbox/support_queue.md").exists());

    // Second seed should not duplicate teams, bots, channels, messages, or runs.
    let counts_before = (
        snapshot.teams.len(),
        snapshot.bots.len(),
        snapshot.channels.len(),
        snapshot.messages.len(),
        snapshot.runs.len(),
    );
    seed::seed(&store, &registry)?;
    let snapshot = store.snapshot()?;
    assert_eq!(
        (
            snapshot.teams.len(),
            snapshot.bots.len(),
            snapshot.channels.len(),
            snapshot.messages.len(),
            snapshot.runs.len(),
        ),
        counts_before
    );

    let general = snapshot.channel_by_name("general").unwrap().clone();
    store.post_message(
        &general.id,
        None,
        bricks::model::Author::user("alex"),
        "persist me",
    )?;
    drop(store);

    let (reopened, is_new) = Store::load_or_init(dir.path())?;
    assert!(!is_new);
    let snapshot = reopened.snapshot()?;
    assert_eq!(snapshot.bots.len(), 4);
    assert_eq!(snapshot.messages.last().unwrap().text, "persist me");
    Ok(())
}

#[test]
fn seeding_twice_produces_the_same_counts_and_ids() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let registry = TemplateRegistry::builtins()?;
    let (store, _) = Store::load_or_init(dir.path())?;

    seed::seed(&store, &registry)?;
    let first = store.snapshot()?;
    let counts = |state: &bricks::model::State| {
        (
            state.teams.len(),
            state.bots.len(),
            state.channels.len(),
            state.messages.len(),
            state.runs.len(),
        )
    };
    let ids = |state: &bricks::model::State| {
        (
            state
                .teams
                .iter()
                .map(|team| team.id.clone())
                .collect::<Vec<_>>(),
            state
                .bots
                .iter()
                .map(|bot| bot.id.clone())
                .collect::<Vec<_>>(),
            state
                .channels
                .iter()
                .map(|channel| channel.id.clone())
                .collect::<Vec<_>>(),
            state
                .messages
                .iter()
                .map(|message| message.id.clone())
                .collect::<Vec<_>>(),
            state
                .runs
                .iter()
                .map(|run| run.id.clone())
                .collect::<Vec<_>>(),
        )
    };
    let (first_counts, first_ids) = (counts(&first), ids(&first));
    assert_eq!(first_counts.0, 1, "one seeded team");
    assert!(first_counts.3 > 0, "seeded messages");
    assert!(first_counts.4 > 0, "seeded runs");

    let report = seed::seed(&store, &registry)?;
    assert_eq!(report.installed_bots, 0, "second seed installs no bots");

    let second = store.snapshot()?;
    assert_eq!(counts(&second), first_counts);
    assert_eq!(ids(&second), first_ids);
    Ok(())
}

#[test]
fn first_boot_via_serve_init_path_seeds_a_populated_workspace() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    // The same initialization `serve` runs on a brand-new data directory:
    // load-or-init the store, build the registry, and apply the first-boot
    // seed decision.
    let (store, _registry) = seed::init_workspace(dir.path(), seed::SeedMode::FirstBoot)?;
    let snapshot = store.snapshot()?;

    assert_eq!(snapshot.teams.len(), 1, "first boot seeds one team");
    let team = &snapshot.teams[0];
    assert!(!snapshot.bots.is_empty(), "first boot seeds template bots");
    assert!(!snapshot.channels.is_empty(), "first boot seeds channels");
    for channel in &snapshot.channels {
        assert_eq!(
            channel.team_id.as_deref(),
            Some(team.id.as_str()),
            "#{} must belong to the seeded team",
            channel.name
        );
        assert!(
            !channel.bot_ids.is_empty(),
            "#{} must have bots on first boot",
            channel.name
        );
        for bot_id in &channel.bot_ids {
            assert!(
                snapshot.bot(bot_id).is_some(),
                "#{} bot {bot_id} must resolve to a seeded bot",
                channel.name
            );
        }
    }
    assert!(
        !snapshot.messages.is_empty(),
        "first boot seeds message history"
    );

    let completed = snapshot
        .runs
        .iter()
        .filter(|run| run.status == RunStatus::Completed)
        .collect::<Vec<_>>();
    assert!(
        !completed.is_empty(),
        "first boot seeds at least one completed run"
    );
    for run in &completed {
        let started_at = run
            .started_at
            .unwrap_or_else(|| panic!("run {} needs started_at", run.id));
        let finished_at = run
            .finished_at
            .unwrap_or_else(|| panic!("run {} needs finished_at", run.id));
        assert!(
            finished_at >= started_at,
            "run {} must finish at or after it started",
            run.id
        );
        let duration_ms = run
            .duration_ms
            .unwrap_or_else(|| panic!("run {} needs duration_ms", run.id));
        assert_eq!(
            duration_ms,
            finished_at
                .signed_duration_since(started_at)
                .num_milliseconds()
                .max(0) as u64,
            "run {} duration_ms must match its timing fields",
            run.id
        );
        assert!(run.steps > 0, "run {} needs steps", run.id);
    }

    // A second boot over the populated directory goes through the same path,
    // sees a non-empty workspace, and seeds nothing new.
    let counts_and_ids = |state: &bricks::model::State| {
        (
            state.teams.iter().map(|t| t.id.clone()).collect::<Vec<_>>(),
            state.bots.iter().map(|b| b.id.clone()).collect::<Vec<_>>(),
            state
                .channels
                .iter()
                .map(|c| c.id.clone())
                .collect::<Vec<_>>(),
            state
                .messages
                .iter()
                .map(|m| m.id.clone())
                .collect::<Vec<_>>(),
            state.runs.iter().map(|r| r.id.clone()).collect::<Vec<_>>(),
        )
    };
    let first_ids = counts_and_ids(&snapshot);
    let (reopened, _registry) = seed::init_workspace(dir.path(), seed::SeedMode::FirstBoot)?;
    let reopened = reopened.snapshot()?;
    assert_eq!(
        counts_and_ids(&reopened),
        first_ids,
        "a second first-boot must not duplicate teams, bots, channels, messages, or runs"
    );
    Ok(())
}

#[test]
fn no_seed_first_boot_starts_empty_via_serve_init_path() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let (store, _registry) = seed::init_workspace(dir.path(), seed::SeedMode::Never)?;
    let snapshot = store.snapshot()?;
    assert!(snapshot.teams.is_empty(), "--no-seed starts with no teams");
    assert!(
        snapshot.channels.is_empty(),
        "--no-seed starts with no channels"
    );
    assert!(snapshot.bots.is_empty(), "--no-seed starts with no bots");
    assert!(
        snapshot.messages.is_empty(),
        "--no-seed starts with no messages"
    );
    assert!(snapshot.runs.is_empty(), "--no-seed starts with no runs");
    Ok(())
}

#[test]
fn templates_parse_and_validate() -> anyhow::Result<()> {
    let registry = TemplateRegistry::builtins()?;
    assert_eq!(registry.list().len(), 4);
    for template in registry.list() {
        assert!(bricks::template::is_valid_handle(&template.handle));
        assert!(
            !template.tools.is_empty(),
            "{} has no tools",
            template.handle
        );
        assert!(!template.instructions.is_empty());
    }
    Ok(())
}

#[test]
fn path_traversal_is_rejected() {
    assert!(bricks::template::safe_relative_path("inbox/queue.md").is_ok());
    assert!(bricks::template::safe_relative_path("../escape").is_err());
    assert!(bricks::template::safe_relative_path("/etc/passwd").is_err());
    assert!(bricks::template::safe_relative_path("a/../../b").is_err());
}
