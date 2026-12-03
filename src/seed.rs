use anyhow::Result;
use chrono::{Duration, Utc};

use crate::model::{Author, Channel, Message, new_id};
use crate::store::Store;
use crate::template::{TemplateRegistry, install_template};

#[derive(Debug, Default)]
pub struct SeedReport {
    pub installed_bots: usize,
    pub channels: usize,
    pub messages: usize,
}

/// Create the demo workspace. Safe to call repeatedly: templates are installed
/// only once and seed messages are only added to an empty message log.
pub fn seed(store: &Store, registry: &TemplateRegistry) -> Result<SeedReport> {
    let mut report = SeedReport::default();
    let existing = store.snapshot()?;

    if existing.channels.is_empty() {
        let now = Utc::now();
        let channels = vec![
            Channel {
                id: new_id("chn"),
                name: "general".to_owned(),
                purpose: "Company-wide updates and the daily huddle".to_owned(),
                bot_ids: Vec::new(),
                created_at: now,
                team_id: None,
            },
            Channel {
                id: new_id("chn"),
                name: "support".to_owned(),
                purpose: "Customer issues, escalations, and queue health".to_owned(),
                bot_ids: Vec::new(),
                created_at: now,
                team_id: None,
            },
            Channel {
                id: new_id("chn"),
                name: "finance".to_owned(),
                purpose: "Invoices, purchase orders, and payments".to_owned(),
                bot_ids: Vec::new(),
                created_at: now,
                team_id: None,
            },
            Channel {
                id: new_id("chn"),
                name: "sales".to_owned(),
                purpose: "Renewals, accounts, and outbound drafts".to_owned(),
                bot_ids: Vec::new(),
                created_at: now,
                team_id: None,
            },
        ];
        store.update(|state| state.channels.extend(channels))?;
    }

    let general_id = store
        .snapshot()?
        .channel_by_name("general")
        .map(|channel| channel.id.clone());

    // Install any template that is not already represented by a bot handle.
    for template in registry.list() {
        let exists = store.snapshot()?.bot_by_handle(&template.handle).is_some();
        if !exists {
            install_template(store, template, general_id.as_deref(), None)?;
            report.installed_bots += 1;
        }
    }

    let state = store.snapshot()?;
    let bot_id =
        |handle: &str| -> Option<String> { state.bot_by_handle(handle).map(|bot| bot.id.clone()) };

    let mut general_bots = state
        .bots
        .iter()
        .map(|bot| bot.id.clone())
        .collect::<Vec<_>>();
    general_bots.sort();
    let support_bots = ["support", "chief"]
        .iter()
        .filter_map(|handle| bot_id(handle))
        .collect::<Vec<_>>();
    let finance_bots = ["invoice", "chief"]
        .iter()
        .filter_map(|handle| bot_id(handle))
        .collect::<Vec<_>>();
    let sales_bots = ["sales", "chief"]
        .iter()
        .filter_map(|handle| bot_id(handle))
        .collect::<Vec<_>>();

    store.update(|state| {
        for channel in &mut state.channels {
            channel.bot_ids = match channel.name.as_str() {
                "general" => general_bots.clone(),
                "support" => support_bots.clone(),
                "finance" => finance_bots.clone(),
                "sales" => sales_bots.clone(),
                _ => channel.bot_ids.clone(),
            };
        }
        report.channels = state.channels.len();

        if state.messages.is_empty() {
            let now = Utc::now();
            let chief = state.bot_by_handle("chief").cloned();
            let general = state.channel_by_name("general").cloned();
            if let (Some(chief), Some(general)) = (chief, general) {
                state.messages.push(Message {
                    id: new_id("msg"),
                    channel_id: general.id,
                    thread_id: None,
                    author: Author::bot(&chief),
                    text: "Morning, Alex. I'm your Chief of Staff. I coordinate @support, @invoice, and @sales.\n\nHit **Run demo** to watch a request go end to end, or mention a specialist below.".to_owned(),
                    created_at: now - Duration::minutes(42),
                    run_id: None,
                });
            }

            let seed_notes = [
                (
                    "support",
                    "Reminder: support standup at 09:30. The queue is in the shared computer.",
                ),
                (
                    "finance",
                    "Invoice batch is due Thursday. Any amount mismatch gets held for review.",
                ),
                (
                    "sales",
                    "Northwind and Helios renew this month. Account notes are in the Sales computer.",
                ),
            ];

            for (offset, (channel_name, text)) in seed_notes.iter().enumerate() {
                if let Some(channel) = state.channel_by_name(channel_name).cloned() {
                    state.messages.push(Message {
                        id: new_id("msg"),
                        channel_id: channel.id,
                        thread_id: None,
                        author: Author::user(&state.user_name),
                        text: (*text).to_owned(),
                        created_at: now - Duration::minutes(30 - offset as i64 * 4),
                        run_id: None,
                    });
                }
            }
        }
        report.messages = state.messages.len();
    })?;

    Ok(report)
}
