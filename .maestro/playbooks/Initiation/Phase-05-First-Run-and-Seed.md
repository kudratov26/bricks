# Phase 05: First Run and Seeded Workspace

This phase removes the guided-demo overlay and replaces it with a calm first-run experience: a fresh install boots into a realistic, populated workspace (team, channels, teammates, a believable conversation and a little run history) instead of an empty shell or a demo wizard. An empty workspace still gets a clear, quiet empty state with direct actions to create a team or install a template.

## Tasks

- [x] Remove the guided-demo experience from the web UI:
  - In `web/app.js`, delete `latestDemoMessage`, `demoFacts`, `demoModal`, `openDemo` and every `data-action` branch for `open-demo`, `demo-approve`, `demo-refresh`, `demo-run-again`, `demo-outbox`; remove the `case "demo"` modal branch and all buttons or links in the rendered UI that open the demo.
  - In `web/app.css`, delete the `.demo-*` rules that are no longer referenced.
  - In `web/index.html` and `web/app.js`, remove any "Run demo" or guided-demo copy left in headers, empty states or footers.
  - Remove the `POST /api/demo/run` route and `run_demo` handler from `src/api.rs`. Leave `Engine::start_demo` in `src/engine.rs` in place because the integration tests call it directly; add a doc comment noting it is a test and mock-provider entry point, not a UI feature.
  - Done: `web/app.js` and `web/index.html` already contained no guided-demo identifiers or copy (earlier phases had rewritten them), so the remaining work was deleting the orphaned `.demo-*` CSS in `web/app.css` (including the `.step-mark` / `.step-main` / `pulse` rules only the demo step list used, plus the responsive `.demo-head` / `.demo-body` / `.demo-cta` overrides), removing the `/api/demo/run` route and `run_demo` handler from `src/api.rs`, and re-documenting `Engine::start_demo` in `src/engine.rs` as a test and mock-provider entry point. Verified with `grep -i demo` (clean in `web/app.js`, `web/app.css`, `web/index.html`, `src/api.rs`), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, full `cargo test`, and a live smoke check that `POST /api/demo/run` now returns 404.

- [x] Turn `src/seed.rs` into a realistic first-run workspace the product could plausibly have been used for a few days:
  - Create one team (for example "Operations") and attach the seeded channels to it via `team_id`, keeping the four channels (`general`, `support`, `finance`, `sales`) with clear purposes and the correct bot membership sets.
  - Install the template bots as today, then seed a small message history with timestamps spread over the past couple of days: a short human request, a bot reply that references real workspace concepts (tickets, invoices, renewals), and at least a couple of realistic channel threads. Do not invent a named person other than the default user, and do not mention demos, seeds or templates in the conversation text.
  - Seed at least one completed `Run` with a linked bot `Message` (`run_id` set), a short ordered `TraceEvent` list (context, tool call, result), `started_at`, `finished_at`, `duration_ms`, and `steps` set so the Activity panel and run trace modal have something real to display on first boot. Keep it idempotent: running `seed()` again must not duplicate messages, runs, bots or channels.
  - Update the `seed` integration behaviour and any existing tests that assert on seeded state, and add a test that calling seed twice produces the same counts.
  - Done: `seed()` now creates an "Operations" team and attaches the four channels (and the template bots, which the UI filters by team) to it, installs the template bots into that team, and seeds six messages spread over the past two days: a support thread (user request plus @support triage reply covering S-1042 to S-1045), a finance thread (user request plus @invoice reply holding INV-2083), and standalone notes in #general and #sales. Each bot reply is linked to a completed `Run` (`run_id` set, matching `bot_id`/`channel_id`/`thread_id`) with `started_at`, `finished_at`, `duration_ms`, `steps`, one `computer_read` tool call, and an ordered trace (`context`, `run_started`, `tool_result`, `run_completed`). History and runs seed as one bundle only into an empty message/run log, so a second `seed()` changes no counts or ids. `SeedReport` gained `teams` and `runs` totals. Updated `tests/store.rs` (team attachment, bot membership sets, timestamp spread, no demo/seed/template wording, run timing/trace/linkage, plus a new double-seed counts-and-ids test) and `tests/agent.rs` (demo completed-run count is now relative to the seeded baseline). Verified with `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and full `cargo test`.

- [ ] Make first boot seed automatically (`src/main.rs`, `src/store.rs` stays as is, `README.md` quickstart):
  - Use the `is_new` flag returned by `Store::load_or_init` in `init_workspace`: when the data directory is brand new (or `state.json` has no teams, bots, channels and messages), call `seed::seed` after building the registry so a fresh `cargo run -- serve` or a fresh Docker volume opens into the populated workspace.
  - Add a `--no-seed` flag to the `serve` subcommand to start empty; keep the existing `seed` subcommand working and keep `--seed` behaviour compatible (it can remain a force-seed alias). Update the log line so it no longer calls the workspace a demo.
  - Ensure `Dockerfile` and `docker-compose.yml` still start clean with no extra steps, and update the README quickstart to describe the seeded first boot and the `--no-seed` flag.

- [ ] Build the calm first-run empty state in `web/app.js` and `web/app.css` (used when a workspace genuinely has no team, channel or bot, for example after `--no-seed` or deleting everything):
  - A centered, understated welcome panel in the main area: product name, one sentence on what Bricks does, and three direct actions: install a template, create a bot, create a team. No modal, no multi-step overlay, no decorative mascot.
  - When a team has no channels selected, the sidebar and main area show concise, actionable empty states using the `.empty-state` primitive and the existing create handlers.
  - The existing `connecting`/error states from Phase 03 stay intact.

- [ ] Add regression tests in `tests/ui_assets.rs` and `tests/` for the seeded boot:
  - Assert `web/app.js` and `web/index.html` contain no guided-demo identifiers (`demoModal`, `open-demo`, `Guided demo`, `Run demo`) and `src/api.rs` no longer routes `/api/demo/run`.
  - Add a Rust test (store or integration level) that initializes a temp data directory via the same path `serve` uses, runs the first-boot seed logic, and asserts the workspace has a team, channels with bots, messages, and at least one completed run with timing fields.

- [ ] Verify the phase end to end:
  - Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`; fix anything reported.
  - Start the server against a brand-new throwaway data directory on a spare port (`cargo run -- serve --port 8795 --data-dir /tmp/bricks-phase5-data &`), then `curl -fsS http://127.0.0.1:8795/api/state` and confirm teams, bots, channels and messages are populated with no `--seed` flag, and that `/api/runs` is non-empty. Confirm `curl -fsS http://127.0.0.1:8795/api/demo/run -X POST` now returns 404/405. Stop the server and remove the temp directory.
