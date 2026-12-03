# Architecture

Bricks is a single Rust binary. It embeds a small web UI and persists
everything to one JSON file. There are no external services to run in `mock`
mode.

```
                ┌──────────────────────────────────────────────┐
                │                  Axum server                 │
   browser ───▶ │  /  /app.css  /app.js   (embedded, no CDN)   │
                │  /api/state /api/events /api/...             │
                │  Server-Sent Events broadcast on store change│
                └───────────────┬──────────────────────────────┘
                                │
                ┌───────────────▼───────────────┐    ┌──────────────────────┐
                │  Engine (agent runtime)        │───▶│  LLM provider        │
                │  context → model → tools → ... │    │  mock | openai-compat│
                └───┬───────────┬──────────┬─────┘    └──────────────────────┘
                    │           │          │
        ┌───────────▼──┐  ┌─────▼──────┐  ┌▼─────────────┐  ┌────────────────┐
        │ Tool registry│  │ Policy     │  │ Sandbox      │  │ Store (JSON)   │
        │ memory/chat/ │  │ allow/ask/ │  │ path-jailed  │  │ atomic write,  │
        │ computer/... │  │ deny +     │  │ workspace per│  │ ordered event  │
        │              │  │ approvals  │  │ bot + shell  │  │ traces, mutex  │
        └──────────────┘  └────────────┘  │ allowlist    │  └────────────────┘
                                          └──────────────┘
        Scheduler (15s tick) ──▶ routines ──▶ Engine
        Workflows recorded from runs ──▶ replayed through policy/approvals
        Learnings proposed ──▶ human review ──▶ memory
```

## Modules

- `src/model.rs` — `Bot`, `Channel`, `Message`, `Run`, `RunEvent`, `Approval`,
  `Routine`, `Workflow`, `Learning`, `MemoryItem`, `Policy`, `Decision`,
  `OutboxItem`, `State`. Everything is `serde` serializable; timestamps are
  UTC RFC 3339.
- `src/store.rs` — `Store`: loads/seeds `state.json`, applies mutations under
  a mutex, writes to a temp file + rename, broadcasts `()` on change. Path
  traversal outside the data dir is rejected.
- `src/seed.rs` — seeds the demo workspace (4 channels, 4 messages, installed
  bot templates). Idempotent.
- `src/template.rs` — `BotTemplate` (instructions, tools, policy, memory,
  workflows, routines, files) and `TemplateRegistry`. Four built-in TOML
  recipes are embedded with `include_str!`.
- `src/engine.rs` — `Engine::start`, `Engine::resume`, `Engine::start_workflow`,
  `Engine::start_routine`, learning approval/rejection. Runs are spawned on
  Tokio tasks; traces are persisted. Tracks parent/child delegation.
- `src/tools.rs` — `Tool`/`ToolRegistry`, `ToolContext`, tool dispatch, and
  policy checks. Tools: `memory_search`, `memory_save`, `chat_history`,
  `chat_post`, `computer_list`, `computer_read`, `computer_write`,
  `computer_run`, `email_send`, `delegate`, `web_fetch` (opt-in).
- `src/sandbox.rs` — `Workspace`: per-bot directory; relative-path validation,
  symlink-escape checks, output truncation, per-command timeout, allowlisted
  shell commands with no shell expansion, no network. `email_send` is a
  simulated local outbox.
- `src/policy.rs` — `allow`/`ask`/`deny` defaults + ordered rules; `ask`
  creates a pending `Approval` and parks the run `waiting_approval`; resume
  re-checks. No self-approval by agents.
- `src/llm.rs` — `LlmProvider` trait; `MockProvider` (deterministic, offline,
  drives the full agent loop incl. delegation and approvals); `OpenAiProvider`
  (OpenAI-compatible `/chat/completions`, tool calls, usage).
- `src/config.rs` — env-driven `Config` (`BRICKS_LLM`, `BRICKS_BASE_URL`,
  `BRICKS_MODEL`, `BRICKS_API_KEY`, `BRICKS_WEB`, `BRICKS_MAX_STEPS`,
  `BRICKS_MAX_DELEGATION_DEPTH`, `BRICKS_COMMANDS`, `BRICKS_TEMPERATURE`).
- `src/schedule.rs` / `src/scheduler.rs` — `daily HH:MM`, weekdays, `fri`,
  `every Nm/Nh`, `@hourly`/`@daily`; 15-second scheduler; disabled by default.
- `src/api.rs` — Axum router; `ApiError`; `GET /api/state`; SSE `/api/events`;
  computer browsing; routine patch; workflow/learning/approval endpoints.
- `src/ui.rs` + `web/` — embedded vanilla-JS no-build-step UI; XSS-safe
  markdown-lite; `EventSource` + polling fallback; guided demo.
- `src/main.rs` — CLI `serve` / `seed`, workspace init + seed, HTTP bind.

## Run lifecycle

1. A `Run` is created (`queued`), then `running`.
2. Context is assembled: system instructions + memory + recent channel
   messages + role notes.
3. The provider is called. Tool calls are validated, policy-checked, executed;
   every step appends ordered `RunEvent`s and `ToolCall`s. Loop bounded by
   `BRICKS_MAX_STEPS`.
4. Terminal state: `completed`, `failed`, `cancelled`, or parked
   `waiting_approval`. On approval/rejection, `Engine::resume` continues.
5. Every store mutation broadcasts `()`; SSE clients refetch `/api/state`.
6. `delegate` starts child runs with `parent_run_id`, bounded
   `BRICKS_MAX_DELEGATION_DEPTH`, no shell recursion, no self-approval; child
   approvals park only the child.
7. `memory_save` / chief self-learning create `pending` `Learning`s, not
   memory. Only human `approve` adds to `memory` (shared learnings shared to
   all bots) and (optionally) writes a note into the bot computer.

## Workflows vs routines

- **Workflow:** replayable, ordered tool-call sequence recorded from a real
  run; `workflow.steps` are tool names + args; replay runs through policy +
  approvals as a fresh `workflow`-mode run; unknown/renamed tools fail the
  replay safely.
- **Routine:** scheduled prompt; starts an `agent`-mode run on a bot/channel
  with a synthetic `@handle` message; scheduler 15s tick; `last_run_at` tracks
  firing. Separate mechanism from workflows; routines may reference workflows
  via prompts.

## Data layout (runtime)

```
<data-dir>/
  state.json                 # atomic, schema-versioned
  computers/<bot-id>/...     # per-bot private workspace
  outbox/                    # local simulated email artifacts (if any)
```

## Web UI

Three-column layout; channels + team left; chat center; operations rail right
(Review / Activity / Team). Guided-demo overlay reads live state. Bot modal:
Profile / Computer / Memory / Automation. Run-trace modal + Save as workflow.
Routine toggles. Template install. Live updates via SSE. Responsive. No build
step; assets embedded; no external fonts/CDNs. All user/bot content escaped.

## Provider boundary

Only `llm.rs` knows about model APIs. The runtime is provider-agnostic. `mock`
keeps the product fully offline and tests deterministic. `openai` targets any
OpenAI-compatible `/v1/chat/completions`. API keys come from env and are never
written to state, traces, logs, or the UI.

## Honest limitations

- **Not a VM.** A bot computer is a path-jailed local directory. Commands are
  allowlisted shell-free execs, but a hostile model + permissive policy could
  still read/write inside that directory. Real per-bot VM/container isolation
  (or a separate process/user/namespace, already noted as a roadmap item) is
  not implemented. The policy/approval layer is the real safety mechanism.
- **No network egress controls.** `computer_run` commands get no shell but not
  a seccomp/namespace sandbox; `web_fetch` is opt-in and unauthenticated. In
  production, run inside a restricted container and egress-limited network.
- **`email_send` is simulated.** It appends to a local outbox; no SMTP/IMAP,
  no real email, no external side effects. Honestly documented.
- **Single-process, single-writer.** One JSON store guarded by a mutex; not a
  multi-node system. Concurrent mutation across processes on one data dir is
  not supported. Broadcast channel can lag slow SSE clients (events dropped;
  clients still poll).
- **No auth.** The server binds `127.0.0.1` by default; binding `0.0.0.0`
  (e.g. in Docker) requires you to add a reverse proxy + auth + TLS. Anyone
  who can reach the port can act as the user, approve actions, and use any
  configured provider key.
- **Memory & workflow quality** depends on the model; approval review exists
  because shared memory and replayable steps can be wrong.
- **Provider streaming/cost** is not modeled in UI; usage is recorded per
  call in traces, not billed.
- **Workflow replay** assumes tool names/args still valid and still gated;
  renamed tools fail safely. Workflow args can reference run variables only
  via literal values; no full templating engine.
- **i18n** not implemented; UI strings are English.
- **No real VM snapshot/branching** of bot computers; back up `<data-dir>`.
