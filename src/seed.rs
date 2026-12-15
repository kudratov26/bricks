use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use tracing::info;

use crate::model::{
    Author, Bot, Channel, ChatMessage, Message, Run, RunMode, RunStatus, Team, ToolCall,
    TraceEvent, new_id,
};
use crate::store::Store;
use crate::template::{TemplateRegistry, install_template};

#[derive(Debug, Default)]
pub struct SeedReport {
    pub installed_bots: usize,
    pub teams: usize,
    pub channels: usize,
    pub messages: usize,
    pub runs: usize,
}

/// Whether (and when) a workspace should be seeded while it initializes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedMode {
    /// Seed only on first boot: a brand-new data directory, or a state file
    /// with no teams, bots, channels, or messages.
    FirstBoot,
    /// Seed unconditionally. Seeding is idempotent, so this only fills in
    /// anything missing.
    Force,
    /// Never seed; start with whatever is already in the data directory.
    Never,
}

/// Load (or create) the store in `data_dir`, build the template registry, and
/// seed according to `seed_mode`. This is the initialization path `serve`
/// uses, so tests can exercise first boot against a temp directory.
pub fn init_workspace(
    data_dir: &Path,
    seed_mode: SeedMode,
) -> Result<(Arc<Store>, Arc<TemplateRegistry>)> {
    let (store, is_new) = Store::load_or_init(data_dir)?;
    let registry = TemplateRegistry::builtins()?;
    let store = Arc::new(store);
    let should_seed = match seed_mode {
        SeedMode::Force => true,
        SeedMode::Never => false,
        SeedMode::FirstBoot => is_new || workspace_is_empty(&store)?,
    };
    if should_seed {
        let report = seed(&store, &registry)?;
        info!(
            installed_bots = report.installed_bots,
            teams = report.teams,
            channels = report.channels,
            messages = report.messages,
            runs = report.runs,
            "first-run workspace seeded"
        );
    }
    Ok((store, Arc::new(registry)))
}

/// True when the workspace has no teams, bots, channels, or messages yet -
/// for example a state file created by an earlier `--no-seed` boot.
fn workspace_is_empty(store: &Store) -> Result<bool> {
    let state = store.snapshot()?;
    Ok(state.teams.is_empty()
        && state.bots.is_empty()
        && state.channels.is_empty()
        && state.messages.is_empty())
}

const SEEDED_CHANNELS: [(&str, &str); 4] = [
    ("general", "Company-wide updates and the daily huddle"),
    ("support", "Customer issues, escalations, and queue health"),
    ("finance", "Invoices, purchase orders, and payments"),
    ("sales", "Renewals, accounts, and outbound drafts"),
];

const TEMPLATE_HANDLES: [&str; 4] = ["chief", "support", "invoice", "sales"];

/// Create the first-run Operations workspace: one team with the four seeded
/// channels, the template bots, a short message history spread over the past
/// couple of days, and completed runs behind the bot replies.
///
/// Safe to call repeatedly: the team, channels, and bots are only created
/// when missing, and the history and runs are only seeded into an empty
/// message and run log, so a second call changes no counts.
pub fn seed(store: &Store, registry: &TemplateRegistry) -> Result<SeedReport> {
    let mut report = SeedReport::default();
    let now = Utc::now();
    // The workspace reads as if it has been in use for a few days: team and
    // channels predate the oldest seeded message by a couple of hours.
    let anchor = now - Duration::days(2) - Duration::hours(1);

    let operations_id = {
        let existing = store.snapshot()?;
        match existing.teams.iter().find(|team| team.name == "Operations") {
            Some(team) => team.id.clone(),
            None => {
                let team = Team {
                    id: new_id("team"),
                    name: "Operations".to_owned(),
                    description: "Day-to-day operations: support queue, invoices, and renewals"
                        .to_owned(),
                    created_at: anchor,
                };
                let id = team.id.clone();
                store.update(|state| state.teams.push(team))?;
                id
            }
        }
    };

    for (name, purpose) in SEEDED_CHANNELS {
        if store.snapshot()?.channel_by_name(name).is_none() {
            store.update(|state| {
                state.channels.push(Channel {
                    id: new_id("chn"),
                    name: name.to_owned(),
                    purpose: purpose.to_owned(),
                    bot_ids: Vec::new(),
                    created_at: anchor,
                    team_id: Some(operations_id.clone()),
                })
            })?;
        }
    }

    let general_id = store
        .snapshot()?
        .channel_by_name("general")
        .map(|channel| channel.id.clone());

    // Install any template that is not already represented by a bot handle.
    let mut installed_bot_ids = Vec::new();
    for template in registry.list() {
        let exists = store.snapshot()?.bot_by_handle(&template.handle).is_some();
        if !exists {
            let bot =
                install_template(store, template, general_id.as_deref(), Some(&operations_id))?;
            installed_bot_ids.push(bot.id);
            report.installed_bots += 1;
        }
    }

    let state = store.snapshot()?;
    let bot_id =
        |handle: &str| -> Option<String> { state.bot_by_handle(handle).map(|bot| bot.id.clone()) };

    let mut general_bot_refs = state.bots.iter().collect::<Vec<_>>();
    general_bot_refs.sort_by(|a, b| a.handle.cmp(&b.handle).then_with(|| a.id.cmp(&b.id)));
    let general_bots = general_bot_refs
        .iter()
        .map(|bot| bot.id.clone())
        .collect::<Vec<_>>();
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

    // History and runs are seeded as one bundle, only into a workspace that
    // has neither yet, so the bot replies always link to their run.
    let mut seeded_messages: Vec<Message> = Vec::new();
    let mut seeded_runs: Vec<Run> = Vec::new();
    if state.messages.is_empty() && state.runs.is_empty() {
        let support = state.bot_by_handle("support").cloned();
        let invoice = state.bot_by_handle("invoice").cloned();
        let general = state.channel_by_name("general").cloned();
        let support_channel = state.channel_by_name("support").cloned();
        let finance_channel = state.channel_by_name("finance").cloned();
        let sales_channel = state.channel_by_name("sales").cloned();
        if let (
            Some(support),
            Some(invoice),
            Some(general),
            Some(support_channel),
            Some(finance_channel),
            Some(sales_channel),
        ) = (
            support,
            invoice,
            general,
            support_channel,
            finance_channel,
            sales_channel,
        ) {
            let user = Author::user(&state.user_name);

            let support_root_id = new_id("msg");
            let support_at = now - Duration::hours(47);
            let support_trigger = "@support Could you triage the queue before standup? \
                 Flag anything urgent, especially the Helios duplicate charge.";
            seeded_messages.push(Message {
                id: support_root_id.clone(),
                channel_id: support_channel.id.clone(),
                thread_id: None,
                author: user.clone(),
                text: support_trigger.to_owned(),
                created_at: support_at,
                run_id: None,
            });
            let (run, reply) = completed_run(CompletedRunSpec {
                bot: &support,
                channel: &support_channel,
                thread_id: Some(support_root_id),
                trigger: support_trigger,
                reply: "Queue triaged - 4 open tickets: 1 urgent, 2 high, 1 normal.\n\n\
                        - **S-1043 Helios Freight (urgent)** - duplicate charge on the \
                        November plan. Refund the duplicate line item and confirm the \
                        invoice id with billing.\n\
                        - **S-1042 Northwind Studio (high)** - export stuck at 90% on a \
                        2.4 GB workspace. Next: the chunked export path.\n\
                        - **S-1045 Atlas Robotics (high)** - webhook failing after the \
                        API key rotation. Next: the rotation checklist.\n\
                        - **S-1044 Marlow & Co (normal)** - sign-in after a password \
                        reset. Next: a private-window retry.\n\n\
                        S-1043 is the one to clear first: Helios renews Dec 18 and the \
                        billing issue is still open.",
                tool_call: ToolCall::new(
                    "computer_read",
                    json!({"path": "inbox/support_queue.md"}),
                ),
                tool_result: "# Support queue - 2026-12-03\n\n\
                              | S-1042 | Northwind Studio | high | Export stuck at 90% for two days |\n\
                              | S-1043 | Helios Freight | urgent | Charged twice for the November plan |\n\
                              | S-1044 | Marlow & Co | normal | Cannot sign in after a password reset |\n\
                              | S-1045 | Atlas Robotics | high | Rotated API key, webhook now failing |",
                started_at: support_at + Duration::seconds(5),
                finished_at: support_at + Duration::seconds(47),
            });
            seeded_runs.push(run);
            seeded_messages.push(reply);

            let finance_root_id = new_id("msg");
            let finance_at = now - Duration::hours(28);
            let finance_trigger = "@invoice Can you check the latest invoice batch against \
                 the purchase orders? Anything held needs a reason I can pass on.";
            seeded_messages.push(Message {
                id: finance_root_id.clone(),
                channel_id: finance_channel.id.clone(),
                thread_id: None,
                author: user.clone(),
                text: finance_trigger.to_owned(),
                created_at: finance_at,
                run_id: None,
            });
            let (run, reply) = completed_run(CompletedRunSpec {
                bot: &invoice,
                channel: &finance_channel,
                thread_id: Some(finance_root_id),
                trigger: finance_trigger,
                reply: "Batch checked against the open purchase orders:\n\n\
                        - INV-2081 Northwind Studio - **match** PO-771 ($4,800.00).\n\
                        - INV-2082 Helios Freight - **match** PO-772 ($2,150.00).\n\
                        - INV-2083 Marlow & Co - **hold**: $9,400.00 invoiced against \
                        $8,900.00 approved on PO-773, a $500.00 difference.\n\n\
                        INV-2083 needs a decision before payment. I have not approved \
                        the mismatched amount.",
                tool_call: ToolCall::new("computer_read", json!({"path": "inbox/invoices.md"})),
                tool_result: "# Incoming invoices - 2026-12-03\n\n\
                              | INV-2081 | Northwind Studio | $4,800.00 | PO-771 | Matches PO |\n\
                              | INV-2082 | Helios Freight | $2,150.00 | PO-772 | Matches PO |\n\
                              | INV-2083 | Marlow & Co | $9,400.00 | PO-773 | PO amount is $8,900.00 |",
                started_at: finance_at + Duration::seconds(5),
                finished_at: finance_at + Duration::seconds(42),
            });
            seeded_runs.push(run);
            seeded_messages.push(reply);

            seeded_messages.push(Message {
                id: new_id("msg"),
                channel_id: general.id.clone(),
                thread_id: None,
                author: user.clone(),
                text: "Morning - standup at 09:30. Support queue first, then the invoice \
                       batch decision, then renewal prep for Helios and Northwind."
                    .to_owned(),
                created_at: now - Duration::hours(26),
                run_id: None,
            });
            seeded_messages.push(Message {
                id: new_id("msg"),
                channel_id: sales_channel.id.clone(),
                thread_id: None,
                author: user,
                text: "Renewal watch: Helios is the risky one until the duplicate charge \
                       is cleared. Northwind is expanding to a second team, so that \
                       renewal should be straightforward."
                    .to_owned(),
                created_at: now - Duration::hours(4),
                run_id: None,
            });
        }
    }

    store.update(|state| {
        for channel in &mut state.channels {
            match channel.name.as_str() {
                "general" => {
                    channel.team_id = Some(operations_id.clone());
                    channel.bot_ids = general_bots.clone();
                }
                "support" => {
                    channel.team_id = Some(operations_id.clone());
                    channel.bot_ids = support_bots.clone();
                }
                "finance" => {
                    channel.team_id = Some(operations_id.clone());
                    channel.bot_ids = finance_bots.clone();
                }
                "sales" => {
                    channel.team_id = Some(operations_id.clone());
                    channel.bot_ids = sales_bots.clone();
                }
                _ => {}
            }
        }
        for bot in &mut state.bots {
            if TEMPLATE_HANDLES.contains(&bot.handle.as_str()) && bot.team_id.is_none() {
                bot.team_id = Some(operations_id.clone());
            }
            if installed_bot_ids.contains(&bot.id) {
                bot.created_at = anchor;
            }
        }
        state.messages.extend(seeded_messages);
        state.runs.extend(seeded_runs);
        report.teams = state.teams.len();
        report.channels = state.channels.len();
        report.messages = state.messages.len();
        report.runs = state.runs.len();
    })?;

    Ok(report)
}

struct CompletedRunSpec<'a> {
    bot: &'a Bot,
    channel: &'a Channel,
    thread_id: Option<String>,
    trigger: &'a str,
    reply: &'a str,
    tool_call: ToolCall,
    tool_result: &'a str,
    started_at: DateTime<Utc>,
    finished_at: DateTime<Utc>,
}

/// Build a completed run and its linked bot reply the way the engine records
/// them: one context event, the run start, the tool call result, and the
/// completion stamp, with timing derived from the start and finish times.
fn completed_run(spec: CompletedRunSpec<'_>) -> (Run, Message) {
    let run_id = new_id("run");
    let message_id = new_id("msg");
    let duration_ms = spec
        .finished_at
        .signed_duration_since(spec.started_at)
        .num_milliseconds()
        .max(0) as u64;
    let run = Run {
        id: run_id.clone(),
        bot_id: spec.bot.id.clone(),
        channel_id: spec.channel.id.clone(),
        thread_id: spec.thread_id.clone(),
        trigger: spec.trigger.to_owned(),
        status: RunStatus::Completed,
        mode: RunMode::Agent,
        parent_run_id: None,
        depth: 0,
        steps: 1,
        transcript: vec![
            ChatMessage::user(spec.trigger),
            ChatMessage::assistant(None, vec![spec.tool_call.clone()]),
            ChatMessage::tool(&spec.tool_call, spec.tool_result),
            ChatMessage::assistant(Some(spec.reply.to_owned()), Vec::new()),
        ],
        pending: Vec::new(),
        pending_index: 0,
        approval_id: None,
        tool_calls: vec![spec.tool_call.clone()],
        workflow_id: None,
        result: Some(spec.reply.to_owned()),
        error: None,
        created_at: spec.started_at - Duration::seconds(5),
        updated_at: spec.finished_at,
        started_at: Some(spec.started_at),
        finished_at: Some(spec.finished_at),
        duration_ms: Some(duration_ms),
        prompt_tokens: 0,
        completion_tokens: 0,
        events: vec![
            TraceEvent {
                seq: 1,
                at: spec.started_at,
                kind: "context".to_owned(),
                title: "Built context from chat and memory".to_owned(),
                detail: json!({"messages": 2}),
            },
            TraceEvent {
                seq: 2,
                at: spec.started_at + Duration::seconds(1),
                kind: "run_started".to_owned(),
                title: format!("{} started", spec.bot.name),
                detail: json!({"trigger": spec.trigger}),
            },
            TraceEvent {
                seq: 3,
                at: spec.started_at + Duration::seconds(8),
                kind: "tool_result".to_owned(),
                title: format!("{} finished", spec.tool_call.name),
                detail: json!({
                    "tool": spec.tool_call.name,
                    "arguments": spec.tool_call.arguments,
                    "result": spec.tool_result,
                }),
            },
            TraceEvent {
                seq: 4,
                at: spec.finished_at,
                kind: "run_completed".to_owned(),
                title: "Run completed".to_owned(),
                detail: json!({"message_id": message_id}),
            },
        ],
    };
    let message = Message {
        id: message_id,
        channel_id: spec.channel.id.clone(),
        thread_id: spec.thread_id,
        author: Author::bot(spec.bot),
        text: spec.reply.to_owned(),
        created_at: spec.finished_at,
        run_id: Some(run_id),
    };
    (run, message)
}
