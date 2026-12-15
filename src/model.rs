use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub fn now() -> DateTime<Utc> {
    Utc::now()
}

pub fn new_id(prefix: &str) -> String {
    format!("{prefix}_{}", uuid::Uuid::new_v4().simple())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthorKind {
    User,
    Bot,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Author {
    pub kind: AuthorKind,
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
}

impl Author {
    pub fn user(name: &str) -> Self {
        Self {
            kind: AuthorKind::User,
            id: "user".to_owned(),
            name: name.to_owned(),
            handle: None,
        }
    }

    pub fn bot(bot: &Bot) -> Self {
        Self {
            kind: AuthorKind::Bot,
            id: bot.id.clone(),
            name: bot.name.clone(),
            handle: Some(bot.handle.clone()),
        }
    }

    pub fn system() -> Self {
        Self {
            kind: AuthorKind::System,
            id: "system".to_owned(),
            name: "Bricks".to_owned(),
            handle: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    pub channel_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<String>,
    pub author: Author,
    pub text: String,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    #[default]
    Allow,
    Ask,
    Deny,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyRule {
    pub tool: String,
    pub decision: Decision,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Policy {
    #[serde(default)]
    pub default: Decision,
    #[serde(default)]
    pub rules: Vec<PolicyRule>,
}

impl Policy {
    pub fn rule_for(&self, tool: &str) -> Option<&PolicyRule> {
        self.rules.iter().find(|rule| {
            rule.tool == tool
                || rule.tool == "*"
                || rule
                    .tool
                    .strip_suffix('*')
                    .is_some_and(|prefix| tool.starts_with(prefix))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryKind {
    #[default]
    Fact,
    Preference,
    Workflow,
    Learning,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryItem {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub kind: MemoryKind,
    #[serde(default)]
    pub source: String,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub shared: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bot {
    pub id: String,
    pub handle: String,
    pub name: String,
    pub title: String,
    pub description: String,
    pub instructions: String,
    pub avatar: String,
    pub tools: Vec<String>,
    #[serde(default)]
    pub policy: Policy,
    #[serde(default)]
    pub memory: Vec<MemoryItem>,
    pub created_at: DateTime<Utc>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub shared: bool,
    #[serde(default)]
    pub owner: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Team {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub purpose: String,
    #[serde(default)]
    pub bot_ids: Vec<String>,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub arguments: Value,
}

impl ToolCall {
    pub fn new(name: &str, arguments: Value) -> Self {
        Self {
            id: new_id("call"),
            name: name.to_owned(),
            arguments,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".to_owned(),
            content: Some(content.into()),
            tool_calls: Vec::new(),
            tool_call_id: None,
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".to_owned(),
            content: Some(content.into()),
            tool_calls: Vec::new(),
            tool_call_id: None,
        }
    }

    pub fn assistant(content: Option<String>, tool_calls: Vec<ToolCall>) -> Self {
        Self {
            role: "assistant".to_owned(),
            content,
            tool_calls,
            tool_call_id: None,
        }
    }

    pub fn tool(call: &ToolCall, content: impl Into<String>) -> Self {
        Self {
            role: "tool".to_owned(),
            content: Some(content.into()),
            tool_calls: Vec::new(),
            tool_call_id: Some(call.id.clone()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    #[default]
    Queued,
    Running,
    WaitingApproval,
    Completed,
    Failed,
    Cancelled,
}

impl RunStatus {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
    #[default]
    Agent,
    Workflow,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceEvent {
    pub seq: u64,
    pub at: DateTime<Utc>,
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub detail: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Run {
    pub id: String,
    pub bot_id: String,
    pub channel_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<String>,
    pub trigger: String,
    #[serde(default)]
    pub status: RunStatus,
    #[serde(default)]
    pub mode: RunMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_run_id: Option<String>,
    #[serde(default)]
    pub depth: u8,
    #[serde(default)]
    pub steps: usize,
    #[serde(default)]
    pub transcript: Vec<ChatMessage>,
    #[serde(default)]
    pub pending: Vec<ToolCall>,
    #[serde(default)]
    pub pending_index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_id: Option<String>,
    #[serde(default)]
    pub tool_calls: Vec<ToolCall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub prompt_tokens: u64,
    #[serde(default)]
    pub completion_tokens: u64,
    #[serde(default)]
    pub events: Vec<TraceEvent>,
}

impl Run {
    /// Stamp the first transition into `Running`. Resuming after a human
    /// approval calls this again and keeps the original start time.
    pub fn mark_started(&mut self) {
        if self.started_at.is_none() {
            self.started_at = Some(now());
        }
    }

    /// Stamp terminal timing. Duration is measured from `started_at`,
    /// falling back to `created_at` for a run that fails before it starts
    /// (or a legacy run loaded without a start stamp).
    pub fn mark_finished(&mut self) {
        let finished_at = now();
        self.finished_at = Some(finished_at);
        let started_at = self.started_at.unwrap_or(self.created_at);
        self.duration_ms = Some(
            finished_at
                .signed_duration_since(started_at)
                .num_milliseconds()
                .max(0) as u64,
        );
        self.updated_at = finished_at;
    }

    pub fn trace(&mut self, kind: &str, title: impl Into<String>, detail: Value) {
        let seq = self.events.len() as u64 + 1;
        self.events.push(TraceEvent {
            seq,
            at: now(),
            kind: kind.to_owned(),
            title: title.into(),
            detail,
        });
        self.updated_at = now();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalStatus {
    #[default]
    Pending,
    Approved,
    Rejected,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Approval {
    pub id: String,
    pub run_id: String,
    pub bot_id: String,
    pub tool: String,
    #[serde(default)]
    pub arguments: Value,
    pub reason: String,
    #[serde(default)]
    pub status: ApprovalStatus,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workflow {
    pub id: String,
    pub bot_id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub steps: Vec<ToolCall>,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_run_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Routine {
    pub id: String,
    pub bot_id: String,
    pub channel_id: String,
    pub name: String,
    pub schedule: String,
    pub prompt: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LearningStatus {
    #[default]
    Pending,
    Approved,
    Rejected,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Learning {
    pub id: String,
    pub bot_id: String,
    pub text: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub status: LearningStatus,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutboxStatus {
    #[default]
    Pending,
    Sent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutboxItem {
    pub id: String,
    pub bot_id: String,
    pub to: String,
    pub subject: String,
    pub body: String,
    #[serde(default)]
    pub status: OutboxStatus,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct State {
    #[serde(default = "state_version")]
    pub version: u32,
    #[serde(default = "default_user")]
    pub user_name: String,
    #[serde(default)]
    pub seq: u64,
    #[serde(default)]
    pub teams: Vec<Team>,
    #[serde(default)]
    pub bots: Vec<Bot>,
    #[serde(default)]
    pub channels: Vec<Channel>,
    #[serde(default)]
    pub messages: Vec<Message>,
    #[serde(default)]
    pub runs: Vec<Run>,
    #[serde(default)]
    pub approvals: Vec<Approval>,
    #[serde(default)]
    pub workflows: Vec<Workflow>,
    #[serde(default)]
    pub routines: Vec<Routine>,
    #[serde(default)]
    pub learnings: Vec<Learning>,
    #[serde(default)]
    pub outbox: Vec<OutboxItem>,
    #[serde(default)]
    pub demo_runs: u32,
}

fn state_version() -> u32 {
    1
}

fn default_user() -> String {
    "alex".to_owned()
}

impl Default for State {
    fn default() -> Self {
        Self {
            version: state_version(),
            user_name: default_user(),
            seq: 0,
            teams: Vec::new(),
            bots: Vec::new(),
            channels: Vec::new(),
            messages: Vec::new(),
            runs: Vec::new(),
            approvals: Vec::new(),
            workflows: Vec::new(),
            routines: Vec::new(),
            learnings: Vec::new(),
            outbox: Vec::new(),
            demo_runs: 0,
        }
    }
}

impl State {
    pub fn next_seq(&mut self) -> u64 {
        self.seq += 1;
        self.seq
    }

    pub fn team(&self, id: &str) -> Option<&Team> {
        self.teams.iter().find(|team| team.id == id)
    }

    pub fn bot(&self, id: &str) -> Option<&Bot> {
        self.bots.iter().find(|bot| bot.id == id)
    }

    pub fn bot_by_handle(&self, handle: &str) -> Option<&Bot> {
        self.bots
            .iter()
            .find(|bot| bot.handle.eq_ignore_ascii_case(handle))
    }

    pub fn channel(&self, id: &str) -> Option<&Channel> {
        self.channels.iter().find(|channel| channel.id == id)
    }

    pub fn channel_by_name(&self, name: &str) -> Option<&Channel> {
        self.channels.iter().find(|channel| channel.name == name)
    }

    pub fn run(&self, id: &str) -> Option<&Run> {
        self.runs.iter().find(|run| run.id == id)
    }

    pub fn approval(&self, id: &str) -> Option<&Approval> {
        self.approvals.iter().find(|approval| approval.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn legacy_run_json(created_at: DateTime<Utc>) -> serde_json::Value {
        serde_json::json!({
            "id": "run_legacy",
            "bot_id": "bot_1",
            "channel_id": "chan_1",
            "trigger": "hello",
            "created_at": created_at.to_rfc3339(),
            "updated_at": created_at.to_rfc3339(),
        })
    }

    #[test]
    fn legacy_run_without_timing_fields_deserializes_with_defaults() {
        let run: Run =
            serde_json::from_value(legacy_run_json(Utc::now())).expect("legacy run should load");
        assert_eq!(run.started_at, None);
        assert_eq!(run.finished_at, None);
        assert_eq!(run.duration_ms, None);
        assert_eq!(run.prompt_tokens, 0);
        assert_eq!(run.completion_tokens, 0);
    }

    #[test]
    fn mark_started_is_idempotent_and_mark_finished_sets_duration() {
        let mut run: Run =
            serde_json::from_value(legacy_run_json(Utc::now())).expect("legacy run should load");
        run.mark_started();
        let started_at = run.started_at.expect("start should be stamped");
        run.mark_started();
        assert_eq!(run.started_at, Some(started_at));
        assert_eq!(run.finished_at, None);

        run.mark_finished();
        let finished_at = run.finished_at.expect("finish should be stamped");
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
    }

    #[test]
    fn timing_and_token_fields_round_trip() {
        let mut run: Run =
            serde_json::from_value(legacy_run_json(Utc::now())).expect("legacy run should load");
        run.mark_started();
        run.prompt_tokens = 120;
        run.completion_tokens = 35;
        run.mark_finished();

        let parsed: Run =
            serde_json::from_value(serde_json::to_value(&run).expect("run should serialize"))
                .expect("run should deserialize");
        assert_eq!(parsed.started_at, run.started_at);
        assert_eq!(parsed.finished_at, run.finished_at);
        assert_eq!(parsed.duration_ms, run.duration_ms);
        assert_eq!(parsed.prompt_tokens, 120);
        assert_eq!(parsed.completion_tokens, 35);
    }
}
