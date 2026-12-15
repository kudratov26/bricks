# Phase 04: Ops Rail and Real Run Data

This phase is where the product meets the runtime. The right-hand operations rail (Review, Activity, Team) and the run trace modal get a clear, scannable design, and the backend starts recording the facts the UI needs to show: elapsed time, token usage from the provider, and cleaner step summaries. Run rows stop showing raw payloads and start telling a person what happened.

## Tasks

- [x] Extend the LLM layer to surface token usage (`src/llm.rs`):
  - Add `pub struct TokenUsage { pub prompt_tokens: u64, pub completion_tokens: u64 }` (derive `Debug, Clone, Copy, Default, Serialize, Deserialize` with serde defaults) and add `pub usage: Option<TokenUsage>` to `LlmResponse` with `#[derive(Default)]` compatibility for existing constructors. Update every `LlmResponse { ... }` literal in `src/llm.rs` so it compiles cleanly (the mock provider returns `usage: None`).
  - In `OpenAiProvider::complete`, parse `usage.prompt_tokens` and `usage.completion_tokens` from the response JSON when present and return them as `Some(TokenUsage)`; tolerate missing or malformed usage as `None`.
  - Done (loop 00001): added `TokenUsage` (serde defaults on both counts) and `LlmResponse.usage: Option<TokenUsage>` in `src/llm.rs`; the mock helpers (`call`, `final_text`) return `usage: None`, and `OpenAiProvider::complete` fills it via a `parse_token_usage` helper that returns `None` for missing, non-integer, negative, or partially-missing usage instead of failing the call. Added unit tests for valid, missing/malformed, and serde-default cases. Verified: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` (34 passed). The model and engine accumulation land in the next task.

- [x] Record run timing and usage in the model and engine (`src/model.rs`, `src/engine.rs`):
  - Add backward-compatible fields to `Run` in `src/model.rs`, all with `#[serde(default, skip_serializing_if = "Option::is_none")]`: `started_at: Option<DateTime<Utc>>`, `finished_at: Option<DateTime<Utc>>`, `duration_ms: Option<u64>`, `prompt_tokens: u64`, `completion_tokens: u64`. Derive defaults so existing `.bricks/state.json` files still load (verify with a deserialization test using a JSON fixture lacking the new fields).
  - In `Engine::advance_run_inner` (`src/engine.rs`), set `started_at` the first time a run moves to `Running` (do not overwrite it on resume after approval), and set `finished_at` plus `duration_ms` whenever the run enters a terminal state: completed (around the completion path near the end of `advance_run_inner`), failed (`fail_run`), and cancelled if that path exists. When a run parks in `WaitingApproval`, leave `finished_at` unset. Accumulate `prompt_tokens` and `completion_tokens` on every `LlmResponse` with usage.
  - Keep the existing `Run::trace` event kinds intact so nothing downstream breaks.
  - Done (loop 00001): added `started_at`/`finished_at`/`duration_ms` (`Option`, `skip_serializing_if = "Option::is_none"`) and `prompt_tokens`/`completion_tokens` (`u64`, `#[serde(default)]` only, so the counts always serialize and read as 0 for legacy runs - the `Option::is_none` skip cannot apply to a `u64`) to `Run` in `src/model.rs`, plus `mark_started()`/`mark_finished()` helpers (start is stamped once and kept across approval resumes; duration is measured from `started_at`, falling back to `created_at` for pre-start failures). In `src/engine.rs`: `advance_run_inner` stamps the start on entering `Running` and accumulates each `LlmResponse.usage` with `saturating_add`; `finish_run` and both `fail_run` branches (including the missing-bot path) stamp finish time; parking in `WaitingApproval` leaves `finished_at` unset; no cancelled path exists in the engine, so nothing was wired there. Added model unit tests for legacy JSON without the new fields, idempotent start, and round-trip. Verified: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` (37 passed). Backend run-metric tests land in the next task.

- [ ] Add backend tests for run metrics in `tests/agent.rs` (or a new `tests/run_metrics.rs`):
  - Use the existing test fixtures (`tests/agent.rs` helpers or the pattern used in `tests/automation.rs`) to run a mock agent run to completion and assert `started_at.is_some()`, `finished_at.is_some()`, `duration_ms.is_some()`, `steps > 0`.
  - Cover the approval path: a run parked in `WaitingApproval` has `finished_at == None`, and after approval and completion it has `finished_at.is_some()` and a non-zero or present duration while `started_at` stayed the original timestamp.
  - Add a model-level test asserting a legacy `Run` JSON without the new fields deserializes with sensible defaults.

- [ ] Redesign the Activity panel in `web/app.js` (`renderActivity`, `workflowCard`, `routineCard`) and its CSS:
  - Group recent runs under day headings using the existing `dayLabel` helper; each run row shows bot avatar, status pill, one-line trigger, relative time, step count, and formatted elapsed time when `duration_ms` is present (use a small `formatDuration(ms)` helper: `1.2s`, `45s`, `2m 05s`)
  - Workflow cards: name, bot, step count, and Run action as a primary/secondary button; routine cards: name, schedule, enabled toggle as an accessible switch or checkbox with visible label, last-run time, and Run now button. Show clear disabled/busy states while an action is in flight using `runAction` or the existing action wrapper.
  - Empty states for runs, workflows and routines use the `.empty-state` primitive with one actionable sentence each; remove references to the guided demo.

- [ ] Redesign the run trace modal in `web/app.js` (`openRun`, `runModal`, `modalShell`) and its CSS:
  - Summary header: bot identity, status pill, trigger text, started time, elapsed duration, steps, and token totals (`prompt + completion` when non-zero, hidden when both are zero)
  - Timeline: each `TraceEvent` rendered with a kind-appropriate icon from `bricksIcon`, a title, time offset or timestamp, and a collapsible "Details" block for `detail` (pretty-printed JSON in a mono block, collapsed by default except for errors)
  - Tool calls section: tool display name via `humanTool`, status, compact arguments rendered as key/value rows or a collapsed JSON block, and the result/error readable without horizontal scrolling
  - Result block: uses the `.card` surface with readable typography; "Save as workflow" remains available for runs with tool calls and uses the primitive button styles

- [ ] Redesign the Review and Team panels (`renderReview`, `approvalCard`, `approvalPreview`, `learningCard`, `renderTeam`, `botModal` / `renderTeam`) and their CSS:
  - Approvals: lead with what the bot wants to do and why (tool display name, bot name, the run trigger it belongs to), show a compact preview of arguments, and place Reject and Approve as clearly differentiated buttons (secondary and primary/danger-safe styling). Keep the jump to run trace.
  - Learnings: proposed text first, proposing bot, a short explanation that approving shares the learning with the team, and Review actions.
  - Outbox: list simulated email items with recipient/subject/status and a short note that delivery is simulated and local.
  - Team panel: bot cards with avatar, name, `@handle`, title, enabled/disabled badge and quick actions (Open, Run/automation), and a templates install entry point using the primitives.

- [ ] Verify the phase end to end:
  - Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`; fix anything reported.
  - Start the server against a throwaway data directory on a spare port (`cargo run -- serve --port 8794 --data-dir /tmp/bricks-phase4-data &`), hit `POST /api/demo/run` (or create a channel, bot and message via the API) and poll `GET /api/runs` until a run completes. Confirm the returned run JSON includes `started_at`, `finished_at`, `duration_ms`, and zero or more token fields without breaking old snapshots. Confirm `/app.css` and `/app.js` return 200. Stop the server and remove the temp directory.
