use std::time::Duration;

use anyhow::{Context, Result, bail};
use async_trait::async_trait;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::model::{ChatMessage, ToolCall, new_id};
use crate::tools::{ToolSpec, truncate_chars};

#[derive(Debug, Clone)]
pub struct LlmBot {
    pub id: String,
    pub handle: String,
    pub name: String,
    pub title: String,
    pub trigger: String,
    pub channel: String,
    pub user: String,
}

#[derive(Debug, Clone)]
pub struct LlmRequest {
    pub bot: LlmBot,
    pub messages: Vec<ChatMessage>,
    pub tools: Vec<ToolSpec>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    #[serde(default)]
    pub prompt_tokens: u64,
    #[serde(default)]
    pub completion_tokens: u64,
}

#[derive(Debug, Clone, Default)]
pub struct LlmResponse {
    pub text: Option<String>,
    pub tool_calls: Vec<ToolCall>,
    pub provider: String,
    pub usage: Option<TokenUsage>,
}

#[async_trait]
pub trait LlmProvider: Send + Sync {
    fn name(&self) -> &str;
    async fn complete(&self, request: LlmRequest) -> Result<LlmResponse>;
}

/// A deterministic, local planner used for the demo and tests. It exercises
/// real tool calls, files, policies, and approvals without requiring an API key.
pub struct MockProvider;

impl MockProvider {
    pub fn new() -> Self {
        Self
    }
}

impl Default for MockProvider {
    fn default() -> Self {
        Self::new()
    }
}

fn call(name: &str, arguments: Value) -> LlmResponse {
    LlmResponse {
        text: None,
        tool_calls: vec![ToolCall::new(name, arguments)],
        provider: "mock".to_owned(),
        usage: None,
    }
}

fn final_text(text: impl Into<String>) -> LlmResponse {
    LlmResponse {
        text: Some(text.into()),
        tool_calls: Vec::new(),
        provider: "mock".to_owned(),
        usage: None,
    }
}

fn call_count(request: &LlmRequest, name: &str) -> usize {
    request
        .messages
        .iter()
        .flat_map(|message| &message.tool_calls)
        .filter(|call| call.name == name)
        .count()
}

fn has_tool(request: &LlmRequest, name: &str) -> bool {
    request.tools.iter().any(|tool| tool.name == name)
}

fn tool_output_contains(request: &LlmRequest, needle: &str) -> bool {
    request
        .messages
        .iter()
        .filter(|message| message.role == "tool")
        .filter_map(|message| message.content.as_deref())
        .any(|content| content.contains(needle))
}

fn last_tool_output(request: &LlmRequest, tool: &str) -> Option<String> {
    let mut iter = request.messages.iter().rev();
    let mut call_name = None;
    for message in iter.by_ref() {
        if message.role == "tool" {
            let id = message.tool_call_id.as_deref();
            let name = request
                .messages
                .iter()
                .flat_map(|item| &item.tool_calls)
                .find(|call| Some(call.id.as_str()) == id)
                .map(|call| call.name.as_str());
            if name == Some(tool) {
                call_name = Some(message.content.clone().unwrap_or_default());
                break;
            }
        }
    }
    call_name
}

fn today() -> String {
    Utc::now().format("%Y-%m-%d").to_string()
}

fn support_report() -> String {
    format!(
        "# Support triage — {}\n\n\
         ## Summary\n\
         - 4 open tickets: 1 urgent, 2 high, 1 normal.\n\
         - Top repeated theme: access and export failures after account changes.\n\n\
         ## Escalations\n\
         - **S-1043 Helios Freight (urgent)** — duplicate charge. Owner: billing. Next: refund packet before the Dec 12 renewal.\n\
         - **S-1042 Northwind Studio (high)** — export stuck at 90% on a 2.4 GB workspace. Owner: support. Next: switch to chunked export.\n\
         - **S-1045 Atlas Robotics (high)** — webhook failing after key rotation. Owner: support. Next: send the rotation checklist and confirm the new secret.\n\n\
         ## Next actions\n\
         1. Reply to Helios with the refund confirmation path.\n\
         2. Walk Northwind through chunked export.\n\
         3. Send Atlas the 24-hour signing-secret checklist.\n\
         4. Close S-1044 if the private-window retry works.\n",
        today()
    )
}

fn invoice_report() -> String {
    format!(
        "# Invoice / PO match — {}\n\n\
         | Invoice | Vendor | Amount | PO | Status |\n\
         |---|---|---|---|---|\n\
         | INV-2081 | Northwind Studio | $4,800.00 | PO-771 | MATCH |\n\
         | INV-2082 | Helios Freight | $2,150.00 | PO-772 | MATCH |\n\
         | INV-2083 | Marlow & Co | $9,400.00 | PO-773 | HOLD — $500.00 over PO |\n\n\
         ## Decision needed\n\
         INV-2083 is $500.00 above the approved amount on PO-773. Hold payment and ask finance whether the PO was amended.\n",
        today()
    )
}

fn sales_report() -> String {
    format!(
        "# Renewal review — {}\n\n\
         ## Priority\n\
         1. **Helios Freight** — Dec 18, $36k, usage -9%, billing issue open. Risk: high. Fix the duplicate charge before the renewal call.\n\
         2. **Northwind Studio** — Dec 12, $48k, usage +18%, expanding to a second team. Risk: low. Lead with the expansion.\n\
         3. **Marlow & Co** — Jan 05, $24k, flat usage, new ops lead. Risk: medium. Offer a fresh onboarding session.\n\
         4. **Atlas Robotics** — Jan 20, $60k, usage +31%, wants SSO and audit logs. Risk: low. Use the security ask as the opener.\n\n\
         ## Drafts\n\
         Draft outreach for all four accounts is in reports/outreach_drafts.md. Nothing sends without approval.\n",
        today()
    )
}

#[async_trait]
impl LlmProvider for MockProvider {
    fn name(&self) -> &str {
        "mock"
    }

    async fn complete(&self, request: LlmRequest) -> Result<LlmResponse> {
        let reads = call_count(&request, "computer_read");
        let writes = call_count(&request, "computer_write");
        let emails = call_count(&request, "email_send");
        let searches = call_count(&request, "memory_search");
        let saves = call_count(&request, "memory_save");
        let delegates = call_count(&request, "delegate");

        match request.bot.handle.as_str() {
            "support" => {
                if has_tool(&request, "computer_read") && reads == 0 {
                    return Ok(call(
                        "computer_read",
                        json!({"path": "inbox/support_queue.md"}),
                    ));
                }
                if has_tool(&request, "computer_read") && reads == 1 {
                    return Ok(call("computer_read", json!({"path": "docs/faq.md"})));
                }
                if has_tool(&request, "computer_write") && writes == 0 {
                    return Ok(call(
                        "computer_write",
                        json!({"path": "reports/triage.md", "content": support_report()}),
                    ));
                }
                if has_tool(&request, "email_send") && emails == 0 {
                    return Ok(call(
                        "email_send",
                        json!({
                            "to": "support-lead@acme.test",
                            "subject": "Support triage — 4 open, 2 escalations",
                            "body": "Triage is ready in reports/triage.md.\n\nUrgent: Helios duplicate charge. High: Northwind export and Atlas webhook. Decision needed on the Helios refund before the Dec 12 renewal."
                        }),
                    ));
                }
                let email_state = last_tool_output(&request, "email_send").unwrap_or_default();
                let email_line = if email_state.contains("rejected") {
                    "The summary email was rejected, so it stays unsent."
                } else if email_state.contains("queued") || email_state.contains("outbox") {
                    "The summary email is in the local outbox for the support lead."
                } else {
                    "I drafted the summary email but have not sent it."
                };
                Ok(final_text(format!(
                    "Support triage is ready.\n\n- 4 open tickets: 1 urgent, 2 high, 1 normal.\n- Escalations: Helios duplicate charge, Northwind export, Atlas webhook.\n- Full breakdown: `reports/triage.md`.\n\n{email_line}"
                )))
            }
            "invoice" => {
                if has_tool(&request, "computer_read") && reads == 0 {
                    return Ok(call("computer_read", json!({"path": "inbox/invoices.md"})));
                }
                if has_tool(&request, "computer_read") && reads == 1 {
                    return Ok(call(
                        "computer_read",
                        json!({"path": "inbox/purchase_orders.md"}),
                    ));
                }
                if has_tool(&request, "computer_read") && reads == 2 {
                    return Ok(call(
                        "computer_read",
                        json!({"path": "docs/payment_rules.md"}),
                    ));
                }
                if has_tool(&request, "computer_write") && writes == 0 {
                    return Ok(call(
                        "computer_write",
                        json!({"path": "reports/invoice_match.md", "content": invoice_report()}),
                    ));
                }
                if has_tool(&request, "email_send") && emails == 0 {
                    return Ok(call(
                        "email_send",
                        json!({
                            "to": "finance@acme.test",
                            "subject": "Invoice batch: 2 match, 1 hold",
                            "body": "The invoice batch is checked.\n\nINV-2081 and INV-2082 match their POs. INV-2083 (Marlow & Co) is $500 over PO-773 and is on hold.\n\nFull report: reports/invoice_match.md"
                        }),
                    ));
                }
                Ok(final_text(
                    "Invoice batch checked.\n\n- INV-2081 Northwind Studio: **match**.\n- INV-2082 Helios Freight: **match**.\n- INV-2083 Marlow & Co: **hold**, $500 above PO-773.\n\nFull report: `reports/invoice_match.md`. The finance summary is waiting in the local outbox/approvals.",
                ))
            }
            "sales" => {
                if has_tool(&request, "computer_read") && reads == 0 {
                    return Ok(call("computer_read", json!({"path": "notes/accounts.md"})));
                }
                if has_tool(&request, "computer_read") && reads == 1 {
                    return Ok(call(
                        "computer_read",
                        json!({"path": "templates/outreach.md"}),
                    ));
                }
                if has_tool(&request, "computer_write") && writes == 0 {
                    return Ok(call(
                        "computer_write",
                        json!({"path": "reports/outreach_drafts.md", "content": sales_report()}),
                    ));
                }
                if has_tool(&request, "email_send") && emails == 0 {
                    return Ok(call(
                        "email_send",
                        json!({
                            "to": "account-owner@acme.test",
                            "subject": "Renewal review: Helios is the risk",
                            "body": "Renewal review is ready in reports/outreach_drafts.md.\n\nPriority: Helios (billing risk), Northwind (expansion), Marlow (new ops lead), Atlas (security ask). Drafts are staged for review."
                        }),
                    ));
                }
                Ok(final_text(
                    "Renewal review is ready.\n\n- **Helios** is the risk: fix the billing issue before Dec 18.\n- **Northwind** is the expansion story: lead with the second team.\n- **Marlow** needs a fresh onboarding for the new ops lead.\n- **Atlas** is a security-led conversation.\n\nDrafts: `reports/outreach_drafts.md`. The review email is staged for approval.",
                ))
            }
            "chief" => {
                if has_tool(&request, "memory_search") && searches == 0 {
                    return Ok(call(
                        "memory_search",
                        json!({"query": "team priorities support invoice renewals"}),
                    ));
                }
                if has_tool(&request, "memory_save") && saves == 0 {
                    return Ok(call(
                        "memory_save",
                        json!({
                            "text": "Thursday triage works best when the support queue and the invoice batch are read from the source files before any summary is written.",
                            "shared": true
                        }),
                    ));
                }
                if has_tool(&request, "delegate") && delegates == 0 {
                    return Ok(call(
                        "delegate",
                        json!({
                            "bot": "support",
                            "task": "Triage the support queue in inbox/support_queue.md. Produce reports/triage.md and queue the summary email for my approval."
                        }),
                    ));
                }
                if has_tool(&request, "delegate") && delegates == 1 {
                    return Ok(call(
                        "delegate",
                        json!({
                            "bot": "invoice",
                            "task": "Check the invoice batch against the purchase orders. Produce reports/invoice_match.md and queue the payment summary for my approval."
                        }),
                    ));
                }
                let waiting = tool_output_contains(&request, "waiting for approval");
                let email_queued = tool_output_contains(&request, "outbox");
                let text = if waiting {
                    "I looped in @support and @invoice. Both finished their first pass; their external emails are waiting in Approvals, and I left one team learning for your review. Nothing else needs you right now.".to_owned()
                } else if email_queued {
                    "Support and invoice are complete. Triage is in reports/triage.md, invoice matching is in reports/invoice_match.md, and both summaries are in the local outbox. I also left a team learning for your review.".to_owned()
                } else {
                    "I checked the team notes and asked the specialists to take their queues. Support is triaging the queue; invoice is matching the batch and will flag the Marlow mismatch.".to_owned()
                };
                Ok(final_text(text))
            }
            _ => {
                if has_tool(&request, "memory_search") && searches == 0 {
                    return Ok(call("memory_search", json!({"query": request.bot.trigger})));
                }
                Ok(final_text(format!(
                    "I checked my memory and the recent conversation for “{}”.\n\nThis workspace is running the built-in demo planner, so I can exercise tools, files, approvals, and delegation but not open-ended reasoning. Set `BRICKS_LLM=openai` with an API key for a real model.",
                    truncate_chars(&request.bot.trigger, 160)
                )))
            }
        }
    }
}

/// Extract token usage from an OpenAI-compatible response, if present.
///
/// Returns `None` when `usage` is missing or either count is missing or
/// not a non-negative integer, so a malformed payload never fails a call.
fn parse_token_usage(response: &Value) -> Option<TokenUsage> {
    let usage = response.get("usage")?;
    Some(TokenUsage {
        prompt_tokens: usage.get("prompt_tokens")?.as_u64()?,
        completion_tokens: usage.get("completion_tokens")?.as_u64()?,
    })
}

pub struct OpenAiProvider {
    client: reqwest::Client,
    base_url: String,
    api_key: Option<String>,
    model: String,
    temperature: Option<f64>,
}

impl OpenAiProvider {
    pub fn new(
        base_url: String,
        api_key: Option<String>,
        model: String,
        temperature: Option<f64>,
    ) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(120))
            .user_agent("bricks/0.1")
            .build()?;
        Ok(Self {
            client,
            base_url: base_url.trim_end_matches('/').to_owned(),
            api_key,
            model,
            temperature,
        })
    }

    fn endpoint(&self) -> String {
        format!("{}/chat/completions", self.base_url)
    }

    fn messages_json(messages: &[ChatMessage]) -> Vec<Value> {
        messages
            .iter()
            .map(|message| match message.role.as_str() {
                "assistant" => {
                    let mut value = json!({"role": "assistant"});
                    if let Some(content) = &message.content {
                        value["content"] = json!(content);
                    }
                    if !message.tool_calls.is_empty() {
                        value["tool_calls"] = json!(message
                            .tool_calls
                            .iter()
                            .map(|call| {
                                json!({
                                    "id": call.id,
                                    "type": "function",
                                    "function": {
                                        "name": call.name,
                                        "arguments": serde_json::to_string(&call.arguments).unwrap_or_else(|_| "{}".to_owned())
                                    }
                                })
                            })
                            .collect::<Vec<_>>());
                    }
                    value
                }
                "tool" => json!({
                    "role": "tool",
                    "tool_call_id": message.tool_call_id,
                    "content": message.content.clone().unwrap_or_default(),
                }),
                role => json!({
                    "role": role,
                    "content": message.content.clone().unwrap_or_default(),
                }),
            })
            .collect()
    }
}

#[async_trait]
impl LlmProvider for OpenAiProvider {
    fn name(&self) -> &str {
        "openai"
    }

    async fn complete(&self, request: LlmRequest) -> Result<LlmResponse> {
        let mut body = json!({
            "model": self.model,
            "messages": Self::messages_json(&request.messages),
        });
        if let Some(temperature) = self.temperature {
            body["temperature"] = json!(temperature);
        }
        if !request.tools.is_empty() {
            body["tools"] = json!(
                request
                    .tools
                    .iter()
                    .map(|tool| json!({
                        "type": "function",
                        "function": {
                            "name": tool.name,
                            "description": tool.description,
                            "parameters": tool.parameters,
                        }
                    }))
                    .collect::<Vec<_>>()
            );
            body["tool_choice"] = json!("auto");
        }

        let mut http = self.client.post(self.endpoint()).json(&body);
        if let Some(key) = &self.api_key {
            http = http.bearer_auth(key);
        }
        let response = http
            .send()
            .await
            .context("call OpenAI-compatible chat completions API")?;
        let status = response.status();
        let raw = response.text().await?;
        if !status.is_success() {
            bail!("LLM API returned {status}: {}", truncate_chars(&raw, 600));
        }
        let value: Value = serde_json::from_str(&raw).context("parse LLM response")?;
        let message = value
            .pointer("/choices/0/message")
            .context("LLM response has no choices[0].message")?;
        let text = message
            .get("content")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        let mut tool_calls = Vec::new();
        if let Some(calls) = message.get("tool_calls").and_then(Value::as_array) {
            for item in calls {
                let name = item
                    .pointer("/function/name")
                    .and_then(Value::as_str)
                    .context("tool call missing function.name")?
                    .to_owned();
                let argument_text = item
                    .pointer("/function/arguments")
                    .map(|value| {
                        value
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| value.to_string())
                    })
                    .unwrap_or_else(|| "{}".to_owned());
                let arguments = serde_json::from_str(&argument_text)
                    .unwrap_or_else(|_| json!({"_raw": argument_text}));
                tool_calls.push(ToolCall {
                    id: item
                        .get("id")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .unwrap_or_else(|| new_id("call")),
                    name,
                    arguments,
                });
            }
        }
        Ok(LlmResponse {
            text,
            tool_calls,
            provider: "openai".to_owned(),
            usage: parse_token_usage(&value),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_token_usage_when_present() {
        let response = json!({
            "choices": [{"message": {"content": "hi"}}],
            "usage": {"prompt_tokens": 120, "completion_tokens": 35, "total_tokens": 155}
        });
        let usage = parse_token_usage(&response).expect("valid usage should parse");
        assert_eq!(usage.prompt_tokens, 120);
        assert_eq!(usage.completion_tokens, 35);
    }

    #[test]
    fn missing_or_malformed_usage_is_none() {
        assert!(parse_token_usage(&json!({})).is_none());
        assert!(parse_token_usage(&json!({"usage": null})).is_none());
        assert!(parse_token_usage(&json!({"usage": {"prompt_tokens": 120}})).is_none());
        assert!(
            parse_token_usage(&json!({"usage": {"prompt_tokens": "120", "completion_tokens": 35}}))
                .is_none()
        );
        assert!(
            parse_token_usage(&json!({"usage": {"prompt_tokens": 120, "completion_tokens": -1}}))
                .is_none()
        );
        assert!(
            parse_token_usage(&json!({"usage": {"prompt_tokens": 12.5, "completion_tokens": 35}}))
                .is_none()
        );
    }

    #[test]
    fn token_usage_deserializes_with_defaults_and_response_defaults_to_none() {
        let usage: TokenUsage = serde_json::from_value(json!({"prompt_tokens": 7})).unwrap();
        assert_eq!(usage.prompt_tokens, 7);
        assert_eq!(usage.completion_tokens, 0);
        let empty: TokenUsage = serde_json::from_value(json!({})).unwrap();
        assert_eq!(empty.prompt_tokens, 0);
        assert_eq!(empty.completion_tokens, 0);
        assert!(LlmResponse::default().usage.is_none());
    }
}
