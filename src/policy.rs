use serde_json::Value;

use crate::config::Config;
use crate::model::{Bot, Decision};
use crate::sandbox::check_command;

#[derive(Debug, Clone)]
pub struct Review {
    pub decision: Decision,
    pub reason: String,
}

/// The rule-based reviewer that sits between the model and a tool call.
///
/// It mirrors the role of the "separate review agent" in Grok Bot's documented
/// permission model: a tool call is allowed, denied, or escalated to a human.
/// Unlike Grok, these rules are structured rather than natural-language; the
/// bot's instructions still provide the natural-language guardrails.
pub fn review(bot: &Bot, tool: &str, arguments: &Value, config: &Config) -> Review {
    if tool == "computer_run" {
        let command = arguments
            .get("command")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if let Err(error) = check_command(command, &config.command_allowlist) {
            return Review {
                decision: Decision::Deny,
                reason: format!("Command blocked by the computer sandbox: {error}"),
            };
        }
    }

    let rule = bot.policy.rule_for(tool);
    let mut decision = rule.map(|rule| rule.decision).unwrap_or(bot.policy.default);
    let mut reason = match rule {
        Some(rule) if !rule.reason.is_empty() => rule.reason.clone(),
        Some(_) => format!("Policy rule for {tool}"),
        None => format!("Default policy: {:?}", bot.policy.default),
    };

    // External side effects get a safety floor even if a template forgot to
    // ask. Internal reads/writes and chat remain governed by the bot policy.
    if matches!(tool, "email_send" | "web_fetch") && decision == Decision::Allow {
        decision = Decision::Ask;
        reason = format!("{tool} has external side effects and needs a human yes.");
    }

    Review { decision, reason }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Policy, PolicyRule};
    use serde_json::json;

    fn bot() -> Bot {
        Bot {
            id: "bot".to_owned(),
            handle: "test".to_owned(),
            name: "Test".to_owned(),
            title: String::new(),
            description: String::new(),
            instructions: String::new(),
            avatar: "T".to_owned(),
            tools: Vec::new(),
            policy: Policy {
                default: Decision::Allow,
                rules: vec![PolicyRule {
                    tool: "email_send".to_owned(),
                    decision: Decision::Ask,
                    reason: "ask".to_owned(),
                }],
            },
            memory: Vec::new(),
            created_at: crate::model::now(),
            enabled: true,
            shared: true,
            owner: "alex".to_owned(),
            team_id: None,
        }
    }

    #[test]
    fn external_actions_need_approval() {
        let config = Config::default();
        assert_eq!(
            review(&bot(), "email_send", &json!({}), &config).decision,
            Decision::Ask
        );
    }

    #[test]
    fn sandbox_denies_unsafe_commands() {
        let config = Config::default();
        let verdict = review(
            &bot(),
            "computer_run",
            &json!({"command": "cat /etc/passwd"}),
            &config,
        );
        assert_eq!(verdict.decision, Decision::Deny);
    }
}
