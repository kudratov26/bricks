# Architecture

Bricks is a single Rust binary. It embeds a small web UI and persists
everything to one JSON file. There are no external services to run in `mock`
mode.

```
                ┌──────────────────────────────────────────────┐
                │                  Axum server                 │
   browser ───▶ │  /  /app.css  /app.js  /icons.js  /fonts/... │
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

- `src/model.rs` - `Bot`, `Channel`, `Message`, `Run`, `TraceEvent`,
  `Approval`, `Routine`, `Workflow`, `Learning`, `MemoryItem`, `Policy`,
  `Decision`, `OutboxItem`, `State`. Everything is `serde` serializable;
  timestamps are UTC RFC 3339. `Run` also carries the run timing and usage
  fields `started_at`, `finished_at`, `duration_ms`, `prompt_tokens`, and
  `completion_tokens`; each has a `#[serde(default)]` (the three timing
  stamps also skip serializing when `None`), so a `state.json` written
  before those fields existed still loads, with them as `None`/`0`.
  `Run::mark_started` stamps the first transition to running (resuming
  after an approval keeps the original start), and `Run::mark_finished`
  stamps the finish and derives `duration_ms` from `started_at`, falling
  back to `created_at`.
- `src/store.rs` — `Store`: loads/seeds `state.json`, applies mutations under
  a mutex, writes to a temp file + rename, broadcasts `()` on change. Path
  traversal outside the data dir is rejected.
- `src/seed.rs` - seeds the first-run workspace (see "Web UI" below).
  `init_workspace` loads or creates the store and applies a `SeedMode`:
  `FirstBoot` (the `serve` default: seed a brand-new data directory, or
  one whose state has no teams, bots, channels, or messages), `Force`
  (`serve --seed` and the standalone `seed` subcommand), or `Never`
  (`serve --no-seed`, start empty). Seeding builds the Operations team
  with `general`, `support`, `finance`, and `sales` channels, installs
  the four template bots (`chief`, `support`, `invoice`, `sales`), and -
  only into an empty message and run log - adds a short recent history
  (6 messages) and 2 completed runs behind the bot replies, timing and
  zero token usage included. Idempotent: the team, channels, and bots
  are created only when missing, and a second call changes no counts.
- `src/template.rs` — `BotTemplate` (instructions, tools, policy, memory,
  workflows, routines, files) and `TemplateRegistry`. Four built-in TOML
  recipes are embedded with `include_str!`.
- `src/engine.rs` — `Engine::start`, `Engine::resume`, `Engine::start_workflow`,
  `Engine::start_routine`, learning approval/rejection. Runs are spawned on
  Tokio tasks; traces are persisted. Tracks parent/child delegation.
  `advance_run` calls `mark_started` when a run enters `running`,
  `finish_run`/`fail_run` call `mark_finished`, and each provider
  response's token usage, when present, is saturating-added to the run's
  `prompt_tokens`/`completion_tokens` totals.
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
- `src/llm.rs` - `LlmProvider` trait; `MockProvider` (deterministic, offline,
  drives the full agent loop incl. delegation and approvals);
  `OpenAiProvider` (OpenAI-compatible `/chat/completions`, tool calls,
  usage). `LlmResponse` carries `usage: Option<TokenUsage>`
  (`prompt_tokens` and `completion_tokens`, both `#[serde(default)]`).
  The OpenAI-compatible provider fills it from the response `usage`
  object via `parse_token_usage`, which returns `None` when either count
  is missing or is not a non-negative integer, so a malformed payload
  never fails a call; `MockProvider` returns `None`, so mock runs record
  0 tokens.
- `src/config.rs` — env-driven `Config` (`BRICKS_LLM`, `BRICKS_BASE_URL`,
  `BRICKS_MODEL`, `BRICKS_API_KEY`, `BRICKS_WEB`, `BRICKS_MAX_STEPS`,
  `BRICKS_MAX_DELEGATION_DEPTH`, `BRICKS_COMMANDS`, `BRICKS_TEMPERATURE`).
- `src/schedule.rs` / `src/scheduler.rs` — `daily HH:MM`, weekdays, `fri`,
  `every Nm/Nh`, `@hourly`/`@daily`; 15-second scheduler; disabled by default.
- `src/api.rs` - Axum router for the JSON API (`GET /healthz`,
  `GET /api/state`, `GET /api/runs` and `GET /api/runs/{id}` exposing the
  run timing and token fields, teams/bots/channels/messages, computer
  browsing, routines, workflows, learnings, approvals, outbox);
  `ApiError`; SSE `/api/events`. There is no demo route: the former
  guided-demo API endpoint was removed with the demo UI, and first-run
  content now comes from `seed.rs` on boot instead.
- `src/ui.rs` + `web/` - embedded vanilla-JS no-build-step UI. `ui.rs`
  handlers serve `web/index.html`, `web/app.css`, `web/app.js`, and
  `web/icons.js` (all embedded with `include_str!`) plus the vendored
  Inter variable font at `/fonts/inter-variable.woff2` (embedded with
  `include_bytes!`); the top-level routes are registered in `main.rs`.
  XSS-safe markdown-lite; `EventSource` + polling fallback; no guided
  demo in the shipped UI.
- `src/main.rs` - CLI `serve` / `seed`; `serve` seeds on first boot by
  default (`--seed` forces seeding, `--no-seed` starts empty); registers
  the `ui.rs` asset routes (`/`, `/app.css`, `/app.js`, `/icons.js`,
  `/fonts/inter-variable.woff2`) and serves `web/assets/` at `/assets`;
  HTTP bind.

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
(Review / Activity / Team). Bot modal: Profile / Computer / Memory /
Automation. Run-trace modal (started/finished, elapsed time, steps, and -
when a provider reported usage - prompt/completion token totals) + Save as
workflow. Routine toggles. Template install. Live updates via SSE with a
polling fallback. No build step and no external fonts or CDNs: the HTML,
CSS, JS, icon script, and font are embedded in the binary (the small SVG
brand marks are served from `web/assets/` at `/assets`). All user/bot
content is escaped and rendered with the XSS-safe markdown-lite renderer.

Design system (neutral dark):

- **Tokens.** One `:root` block in `web/app.css` holds the palette
  (`--bg: #0a0a0c`, soft/panel surfaces, `--text: #f2f2f5`, muted text,
  `--line`, the blue `--accent` family, and green/amber/red/blue status
  colors), spacing (`--space-1` to `--space-8`), radii, shadows, type
  scale and leading, motion durations, the `--focus-ring`, and safe-area
  insets. The `body` rule paints a flat `var(--bg)`; there are no
  decorative body gradients.
- **Font and icons.** The vendored Inter variable font
  (`web/assets/fonts/inter-variable.woff2`) is declared with `@font-face`
  in `web/app.css`, embedded in the binary by `src/ui.rs`, and served at
  `/fonts/inter-variable.woff2` with an immutable cache header; `--font`
  falls back to the system sans stack. `web/icons.js` is a
  dependency-free inline SVG set: it defines
  `window.bricksIcon(name, size)` over 26 stroke icon paths, rendered
  into `data-icon` slots in `web/index.html` and through the `icon(...)`
  helper in `web/app.js` (generated SVGs are `aria-hidden` and not
  focusable). `web/index.html` sets
  `<meta name="theme-color" content="#0a0a0c">`, matching `--bg`.
- **Primitives.** Shared building blocks in `web/app.css` are reused
  across the shell, the ops rail, and the modals: `.btn` variants
  (primary/accent, secondary, ghost, danger/red, green, and small, with
  disabled and busy states), `.icon-btn`/`.icon-btn-sm`, `.mini-btn`,
  status `.pill`/`.badge` variants (neutral/green/amber/red/blue),
  `.tabs`/`.tab`, `.switch`, `.field` with `.input`/`.select`/textarea,
  `.card`, and `.chip`.
- **Keyboard, touch, and motion.** A skip link jumps to the conversation;
  landmarks and regions are labelled (`role="log"` with `aria-live` on the
  message list, `tablist`/`tab`/`tabpanel` for the ops rail and the bot
  modal with roving tabindex and Left/Right/Home/End keys, `aria-expanded`
  and `aria-controls` on the drawer toggles and the mention listbox); the
  `:focus-visible` ring comes from `--focus-ring`; opening a modal moves
  focus to its first field (the header close button is the fallback) and
  closing restores focus to the opener, as do the drawers, with panels
  behind an open drawer made `inert` and focus kept in the dialog/drawer
  across repaints. `@media (pointer: coarse)` raises interactive controls
  to at least 44px targets and hides keyboard shortcut hints; safe-area
  insets keep the composer and drawers clear of notches;
  `@media (prefers-reduced-motion: reduce)` collapses animation and
  transition durations and smooth scrolling. The text tokens are
  contrast-guarded on their surfaces by `tests/ui_assets.rs`. Layout
  collapses to drawers at the 1180px, 820px, and 560px breakpoints.
- **First run.** There is no guided-demo overlay, button, or route in the
  shipped UI. A default `serve` boot seeds the Operations workspace (see
  `src/seed.rs`), so the UI opens populated; with `--no-seed` (or any
  empty workspace) the chat shows a calm welcome panel with install and
  create actions instead.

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
- **Provider streaming and cost** are not modeled. Token usage is recorded
  per run (`prompt_tokens`/`completion_tokens` on `Run`, accumulated from
  each provider response that reports it) and shown in the run trace when
  it is non-zero; a provider that reports no usage (including `mock`, and
  the seeded runs) leaves the totals at 0. There is no price table and no
  cost estimate or billing, and responses are whole request/response
  completions (nothing streams tokens to the UI).
- **No guided demo; first boot seeds example content.** The shipped UI has
  no demo overlay or button and `src/api.rs` exposes no demo route. A
  default `serve` boot on a brand-new or empty data directory seeds the
  Operations example workspace from `src/seed.rs` (its messages and
  completed runs are canned examples with 0 recorded tokens, not model
  output produced at boot); `serve --no-seed` starts empty instead.
- **Workflow replay** assumes tool names/args still valid and still gated;
  renamed tools fail safely. Workflow args can reference run variables only
  via literal values; no full templating engine.
- **i18n** not implemented; UI strings are English.
- **No real VM snapshot/branching** of bot computers; back up `<data-dir>`.
