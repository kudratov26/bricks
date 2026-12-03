use bricks::{Store, TemplateRegistry, seed};

#[test]
fn seed_is_idempotent_and_persists() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let registry = TemplateRegistry::builtins()?;
    let (store, is_new) = Store::load_or_init(dir.path())?;
    assert!(is_new);

    let report = seed::seed(&store, &registry)?;
    assert_eq!(report.installed_bots, 4);
    assert_eq!(report.channels, 4);

    let snapshot = store.snapshot()?;
    assert_eq!(snapshot.bots.len(), 4);
    assert_eq!(snapshot.channels.len(), 4);
    assert!(snapshot.bot_by_handle("support").is_some());
    assert!(snapshot.bot_by_handle("chief").is_some());
    assert!(!snapshot.messages.is_empty());

    let support = snapshot.bot_by_handle("support").unwrap();
    let computer = store.computer_dir(&support.id);
    assert!(computer.join("inbox/support_queue.md").exists());

    // Second seed should not duplicate bots or messages.
    let before_messages = snapshot.messages.len();
    seed::seed(&store, &registry)?;
    let snapshot = store.snapshot()?;
    assert_eq!(snapshot.bots.len(), 4);
    assert_eq!(snapshot.messages.len(), before_messages);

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
