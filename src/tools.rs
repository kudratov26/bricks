use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::{Value, json};

use crate::model::Bot;

#[derive(Debug, Clone, Serialize)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub parameters: Value,
}

const ALL: &[(&str, &str, &str)] = &[
    (
        "computer_list",
        "List files and folders inside your private computer workspace.",
        r#"{"type":"object","properties":{"path":{"type":"string","description":"Relative directory path; use '.' for the workspace root."}},"additionalProperties":false}"#,
    ),
    (
        "computer_read",
        "Read a UTF-8 text file from your private computer workspace.",
        r#"{"type":"object","properties":{"path":{"type":"string","description":"Relative file path."}},"required":["path"],"additionalProperties":false}"#,
    ),
    (
        "computer_write",
        "Write a UTF-8 text file inside your private computer workspace, creating parent directories.",
        r#"{"type":"object","properties":{"path":{"type":"string","description":"Relative file path."},"content":{"type":"string","description":"Full file content."}},"required":["path","content"],"additionalProperties":false}"#,
    ),
    (
        "computer_run",
        "Run a read-only command from the workspace allowlist inside your private computer. No shell, no absolute paths, no '..'.",
        r#"{"type":"object","properties":{"command":{"type":"string","description":"Example: 'ls inbox' or 'cat notes/team.md'."}},"required":["command"],"additionalProperties":false}"#,
    ),
    (
        "memory_search",
        "Search your durable memory and recent channel messages for relevant context.",
        r#"{"type":"object","properties":{"query":{"type":"string","description":"Keywords or a short question."}},"required":["query"],"additionalProperties":false}"#,
    ),
    (
        "memory_save",
        "Save a durable note. shared=true submits a team learning for owner review when the bot is shared.",
        r#"{"type":"object","properties":{"text":{"type":"string"},"shared":{"type":"boolean","description":"Team-wide learning that requires review."}},"required":["text"],"additionalProperties":false}"#,
    ),
    (
        "chat_history",
        "Read recent messages from the current channel or thread.",
        r#"{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":50}},"additionalProperties":false}"#,
    ),
    (
        "chat_post",
        "Post an intermediate message to the current chat thread. Use sparingly; the final answer is posted automatically.",
        r#"{"type":"object","properties":{"text":{"type":"string"}},"required":["text"],"additionalProperties":false}"#,
    ),
    (
        "delegate",
        "Hand a concrete task to another bot by handle and wait for its result. Use for specialist work, not for chit-chat.",
        r#"{"type":"object","properties":{"bot":{"type":"string","description":"Target handle without @."},"task":{"type":"string","description":"Outcome, context, and the artifact to return."}},"required":["bot","task"],"additionalProperties":false}"#,
    ),
    (
        "email_send",
        "Queue an external email in the local outbox. In this build delivery is simulated; policy normally requires a human approval first.",
        r#"{"type":"object","properties":{"to":{"type":"string"},"subject":{"type":"string"},"body":{"type":"string"}},"required":["to","subject","body"],"additionalProperties":false}"#,
    ),
    (
        "web_fetch",
        "Fetch a public http(s) page as text. Disabled unless the server sets BRICKS_WEB=1; policy normally asks first.",
        r#"{"type":"object","properties":{"url":{"type":"string","description":"Public http(s) URL."}},"required":["url"],"additionalProperties":false}"#,
    ),
];

pub fn all_specs() -> Vec<ToolSpec> {
    ALL.iter()
        .map(|(name, description, schema)| ToolSpec {
            name,
            description,
            parameters: serde_json::from_str(schema).expect("valid tool schema"),
        })
        .collect()
}

pub fn specs_for(bot: &Bot) -> Vec<ToolSpec> {
    all_specs()
        .into_iter()
        .filter(|spec| bot.tools.iter().any(|tool| tool == spec.name))
        .collect()
}

pub fn arg_str<'a>(arguments: &'a Value, key: &str) -> Result<&'a str> {
    arguments
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .with_context(|| format!("missing argument {key:?}"))
}

/// Like `arg_str`, but preserves leading/trailing whitespace (for file and
/// email bodies). Empty strings are allowed.
pub fn arg_text<'a>(arguments: &'a Value, key: &str) -> Result<&'a str> {
    arguments
        .get(key)
        .and_then(Value::as_str)
        .with_context(|| format!("missing argument {key:?}"))
}

pub fn optional_str<'a>(arguments: &'a Value, key: &str) -> Option<&'a str> {
    arguments
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

pub fn optional_usize(arguments: &Value, key: &str) -> Option<usize> {
    arguments
        .get(key)
        .and_then(Value::as_u64)
        .map(|value| value as usize)
}

pub fn optional_bool(arguments: &Value, key: &str, default: bool) -> bool {
    arguments
        .get(key)
        .and_then(Value::as_bool)
        .unwrap_or(default)
}

pub fn compact_json(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "{}".to_owned())
}

pub fn truncate_chars(input: &str, max: usize) -> String {
    if input.chars().count() <= max {
        return input.to_owned();
    }
    let mut out = input.chars().take(max).collect::<String>();
    out.push('…');
    out
}

pub fn describe_tools(bot: &Bot) -> String {
    specs_for(bot)
        .iter()
        .map(|spec| format!("- {}: {}", spec.name, spec.description))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn parse_mentions(text: &str) -> Vec<String> {
    let chars = text.chars().collect::<Vec<_>>();
    let mut mentions = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] != '@' {
            index += 1;
            continue;
        }
        if index > 0 && (chars[index - 1].is_alphanumeric() || chars[index - 1] == '_') {
            index += 1;
            continue;
        }
        let mut end = index + 1;
        while end < chars.len()
            && (chars[end].is_ascii_alphanumeric() || chars[end] == '-' || chars[end] == '_')
        {
            end += 1;
        }
        if end > index + 1 {
            let handle = chars[index + 1..end]
                .iter()
                .collect::<String>()
                .to_ascii_lowercase();
            if !mentions.contains(&handle) {
                mentions.push(handle);
            }
        }
        index = end;
    }
    mentions
}

pub fn json_error(error: impl std::fmt::Display) -> String {
    format!("ERROR: {error}")
}

pub fn ensure_text_size(label: &str, text: &str, max: usize) -> Result<()> {
    if text.len() > max {
        bail!("{label} is too long ({} bytes); limit is {max}", text.len());
    }
    Ok(())
}

pub fn tool_result_json(value: Value) -> String {
    json!(value).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mentions_are_deduped_and_ignore_emails() {
        assert_eq!(
            parse_mentions("hey @Support and @invoice, cc @support@example.com"),
            vec!["support".to_owned(), "invoice".to_owned()]
        );
        assert_eq!(
            parse_mentions("@chief-of-staff please"),
            vec!["chief-of-staff"]
        );
    }

    #[test]
    fn tool_specs_are_valid_json() {
        assert!(all_specs().iter().all(|spec| spec.parameters.is_object()));
    }
}
