# Bricks

**Self-hosted AI teammates with their own computers.**

Bricks is a Rust reference implementation of the mechanics behind
[Grok Bot](https://grok.com/product/bot): specialist bots that work in chat,
each with an isolated computer workspace, tools, memory, routines, approval
gates, and bot-to-bot delegation.

> This is an independent, local-first project. It is not affiliated with xAI /
> SpaceXSI and does not contain proprietary Grok code.

## Why this exists

The [research dossier](RESEARCH.md) captures the public evidence for how Grok Bot
works — an agent with a computer, chat teammates, routines, multi-bot chains,
reviewable memory, and policy-gated actions. Bricks turns those mechanics into a
small, inspectable Rust system you can run on your own machine.

## Status

Milestones are committed individually:

- [x] **M1** — Research dossier + Rust scaffold
- [x] **M2** — Chat workspace, bots, persistent store
- [x] **M3** — Agent runtime, per-bot computers, policy + approvals, delegation, providers
- [x] **M4** — Routines, replayable workflows, reviewable memory
- [x] **M5** - Web UI
- [x] **M6** — Documentation, container, final polish

### Polish milestones (Initiation playbook)

- [x] **Design system and primitives** - neutral dark token system in
  `web/app.css`, vendored Inter variable font embedded in the binary and
  served at `/fonts/inter-variable.woff2`, inline SVG icon set in
  `web/icons.js`, and shared controls (buttons, icon buttons, pills/badges,
  tabs, fields, cards, chips) with visible focus states.
- [x] **Shell and conversation** - refined three-column workspace: sidebar
  with team, channels and teammates, readable grouped message stream, and a
  focused composer.
- [x] **Ops rail with run metrics** - Review / Activity / Team rail and run
  traces with elapsed time and, when a provider reports it, prompt and
  completion token usage. Run timing and usage fields load with defaults, so
  older `state.json` files still work.
- [x] **First-run seed** - a default `cargo run -- serve` on a brand-new or
  empty data directory seeds the Operations team, its channels, the template
  bots, a short recent conversation, and completed runs behind the replies.
  `--no-seed` starts empty instead.
- [x] **Mobile and accessibility** - responsive drawers, 44px touch targets
  on coarse pointers, safe-area insets, keyboard navigation and focus
  management, reduced-motion support, and contrast-guarded text tokens.

## Quickstart

```bash
cargo run -- serve
```

On first boot (a brand-new data directory, or an empty one) this seeds a
realistic workspace - an Operations team, its channels, the template bots, a
short recent conversation, and completed runs - so the UI opens populated
rather than empty. The same happens on a fresh Docker volume with no extra
steps. To start empty instead:

```bash
cargo run -- serve --no-seed
```

`--seed` remains available to force-seed on any boot (seeding is idempotent),
as does the standalone `cargo run -- seed` subcommand. With `--no-seed` the
workspace starts empty and the UI shows a welcome panel with install and
create actions instead of seeded content.

Then open <http://127.0.0.1:8787> or drive the API:

```bash
# Add your own team + bot on top of the seeded workspace:
curl -X POST http://127.0.0.1:8787/api/teams -H 'content-type: application/json' -d '{"name":"My Team"}'
curl -X POST http://127.0.0.1:8787/api/bots -H 'content-type: application/json' -d '{"name":"My Bot"}'

# See what is waiting on a human
curl http://127.0.0.1:8787/api/approvals
curl http://127.0.0.1:8787/api/learnings
```

The default `mock` provider is deterministic and offline. To use a real
OpenAI-compatible model:

```bash
BRICKS_LLM=openai \
BRICKS_API_KEY=... \
BRICKS_BASE_URL=https://api.x.ai/v1 \
BRICKS_MODEL=grok-4 \
cargo run -- serve
```

### Routines and workflows

- Templates install routines with schedules such as `daily 08:00 weekdays`.
  They start disabled; run one immediately with
  `POST /api/routines/{id}/run`, or set `enabled = true` in the template.
- Any run with tool calls can become a replayable workflow:
  `POST /api/workflows` with `{"run_id": "...", "name": "Replay triage"}`.
  Replay it with `POST /api/workflows/{id}/run`.
- Shared bot learnings are proposals. Approve or reject them with
  `POST /api/learnings/{id}/approve` and `/reject`.

The scheduler checks routines every 15 seconds while the server is running.

### Web UI

Open <http://127.0.0.1:8787> after `cargo run -- serve`. The vanilla-JS,
no-build-step UI is embedded in the binary with no CDNs (the Inter variable
font and the inline SVG icons are served locally too) and ships with:

- a **neutral dark design system**: one token block for palette, spacing,
  radii, shadows, type, motion and focus rings, flat surfaces with no
  decorative body gradients, the vendored Inter font at
  `/fonts/inter-variable.woff2`, and an inline SVG icon set at `/icons.js`
  shared by the shell, the ops rail and the modals;
- a **seeded first-run workspace**: on a brand-new or empty data directory
  the UI opens populated with the Operations team, its channels, the
  template bots, a short recent conversation and completed runs; start with
  `--no-seed` for an empty workspace with a welcome panel instead;
- a three-column workspace built on shared primitives: channels + team on
  the left, chat in the middle, and an operations rail on the right with
  **Review** (approvals, learnings, outbox), **Activity** (run traces,
  replayable workflows, routines), and **Team** (bots);
- **approval review** with tool arguments, approve/reject, and a jump to the
  run trace; **learn review** for shared memory;
- a **bot computer browser**: per-bot private workspaces with folder browsing
  and file reading (`GET /api/bots/{id}/computer`, `/computer/file`);
- **run traces**: full event timeline, tool calls, started/finished and
  elapsed time, prompt/completion token totals when the provider reports
  usage (the offline `mock` provider and the seeded runs record 0; there is
  no cost estimate), and *Save as workflow*;
- **routine toggles** (`PATCH /api/routines/{id} {"enabled": true}`) and
  *Run now*; **template install** from the catalog;
- **live updates** via Server-Sent Events at `GET /api/events`, with polling
  fallback;
- **mobile and accessibility support**: sidebar and ops rail become drawers
  on narrower viewports, coarse pointers get at least 44px targets and
  safe-area insets, shortcut hints hide on touch, and the UI has a skip
  link, labelled landmarks and live regions, keyboard-operable tabs, lists
  and mentions, a visible `:focus-visible` ring, modal focus that
  moves in on open and returns on close, and `prefers-reduced-motion`
  support; text tokens are contrast-guarded by tests;
- everything rendered with escaped markdown-lite (no XSS);
- a **local outbox** view - `email_send` is simulated, nothing leaves the
  machine.

### Run in Docker

```bash
# deterministic offline provider; data persists in a named volume
docker compose up --build
# or plain Docker:
docker build -t bricks .
docker run --rm -p 8787:8787 -v bricks-data:/data bricks
```

Open <http://127.0.0.1:8787>. The container binds `0.0.0.0` and stores state
in `/data`; it ships **no auth**, so put it behind a reverse proxy + auth if
exposed beyond localhost. Copy `.env.example` for provider settings.

## Documentation

- [RESEARCH.md](RESEARCH.md) — evidence from official Grok Bot pages
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — architecture, run lifecycle, honest limitations
- `.env.example` — environment variables for provider + behavior
- `Dockerfile`, `docker-compose.yml`, `.dockerignore` — container packaging
- `.github/workflows/ci.yml` — fmt + clippy + tests

## License

MIT
