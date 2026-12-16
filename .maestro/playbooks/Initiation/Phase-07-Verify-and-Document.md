# Phase 07: Verify and Document

This final phase locks the work in: it runs the full CI-equivalent checks, performs an end-to-end smoke test of the real server against a fresh data directory, adds a small design-system guard test suite so future edits cannot quietly reintroduce brown colors or decorative gradients, and updates the documentation to match what the product now does.

## Tasks

- [x] Run the full validation suite from a clean state and fix every failure:
  - `cargo fmt --check`
  - `cargo clippy --all-targets -- -D warnings`
  - `cargo test`
  - If the vendored font exists, confirm `web/assets/fonts/inter-variable.woff2` is committed and not ignored by `.gitignore`; confirm no CDN URLs exist in `web/index.html`, `web/app.css` or `web/app.js` (`grep -nE 'https?://' web/index.html web/app.css web/app.js` should only show links in user content or documentation comments, not asset loads).

  Completion note (run 00001): ran `cargo clean` first (removed 10,742 files / 5.2 GiB, `target/` gone), then from that clean state `cargo fmt --check` passed, `cargo clippy --all-targets -- -D warnings` passed with no warnings, and `cargo test` passed (65 tests: 16 unit, 6 agent, 4 automation, 6 store, 33 `ui_assets`; 0 failed). No failures to fix and no code changes were needed. The vendored font exists at `web/assets/fonts/inter-variable.woff2` (48,368 bytes, sha256 `7607354f1c7c3affaa83d5efbc70b35528d5f4a9d2976f5537c21a5ffc9caa90`), is tracked by git (`git ls-files` lists it), and `git check-ignore` reports it as not ignored (exit 1); it is embedded in `src/ui.rs` and served at `/fonts/inter-variable.woff2`. `grep -nE 'https?://' web/index.html web/app.css web/app.js` returned no matches at all (exit 1), so there are no CDN or other external asset loads in those files. Pre-existing untracked `.github/hooks/` and `.jsmhq/` tool-config files were left untouched; they predate this run and belong to the final-cleanup task, not this validation task.

- [x] Add or finalize a concise design-system guard in `tests/ui_assets.rs` so later changes keep the new bar:
  - Neutral palette guard: `web/app.css` does not contain the old warm palette literals (`#0f0d0b`, `#e2603f`, `#f08a64`, `#181411`, `#241e19`) anywhere.
  - No decorative body gradients: `body { ... }` block in `web/app.css` does not contain `radial-gradient` or `linear-gradient`.
  - Primitives and icons guard: `web/icons.js` defines `window.bricksIcon`, every icon name referenced from `web/index.html` and `web/app.js` exists in `web/icons.js`, and `web/app.css` contains `:focus-visible`, `prefers-reduced-motion`, and `pointer: coarse` rules.
  - First-run guard: `web/app.js` has no guided-demo identifiers and `web/index.html` does not reference the demo.
  - Contrast guard from Phase 06 still passes with the final token values.

  Completion note (run 00001): added `design_system_guard_keeps_neutral_palette_primitives_and_first_run` in `tests/ui_assets.rs` (with small scanning helpers `leading_quoted`, `add_unique_name`, `ternary_branch_names`, `quoted_strings`). It asserts the old warm palette literals (`#0f0d0b`, `#e2603f`, `#f08a64`, `#181411`, `#241e19`) appear nowhere in `web/app.css` (case-insensitive); the standalone background-painting `body` rule contains neither `radial-gradient` nor `linear-gradient` (the one legitimate linear fade elsewhere in the stylesheet is untouched); `web/icons.js` defines `window.bricksIcon` and every icon name referenced from `web/index.html`/`web/app.js` exists in its paths lookup (21 referenced names found by scanning `data-icon` slots, quoted and ternary `icon(...)` first arguments, the `traceIcon` map, the `chipIcon` ternary and `emptyOps` third arguments, against 26 defined names); `web/app.css` contains `:focus-visible`, `prefers-reduced-motion` and `pointer: coarse`; and neither `web/app.js` nor `web/index.html` contains `demo` at all. The Phase 06 contrast test `text_tokens_meet_wcag_contrast_on_their_surfaces` still passes with the final token values in the same run. Verification: `cargo fmt --check` clean, `cargo clippy --all-targets -- -D warnings` clean, `cargo test --test ui_assets` 34 passed; a mutation check (temporarily renaming one `icon("plus")` call to `icon("bogus-phase7")`) made the guard fail with the expected message and was reverted, after which the guard passes again. No web assets or application code changed, only the test file.

- [ ] Perform an end-to-end smoke test against a fresh server and record the results in the task summary:
  - Start `cargo run -- serve --port 8797 --data-dir /tmp/bricks-phase7-data &` with no other flags and wait for `/healthz` to return `ok`.
  - Verify `GET /` returns 200 with the new `theme-color`, `GET /app.css` and `GET /icons.js` return 200, and `GET /api/state` shows the seeded team, bots, channels, messages and at least one completed run.
  - Exercise the API end to end with `curl`: create a channel, send a message mentioning a bot, poll `GET /api/runs` until the run reaches a terminal or waiting state, confirm the run JSON carries `started_at`/`duration_ms` fields, and confirm `GET /api/approvals` and `GET /api/runs/{id}` respond sensibly.
  - Stop the server, delete `/tmp/bricks-phase7-data`, and make sure no background server process from this playbook is left running (`pgrep -fa 'bricks serve'`).

- [ ] Update `docs/ARCHITECTURE.md` to reflect the final state:
  - Update the Web UI section to describe the neutral dark design system (token block, vendored Inter font embedded in the binary at `/fonts/inter-variable.woff2`, inline SVG icon set at `/icons.js`), the component primitives, keyboard/touch accessibility support, and the seeded first-run workspace replacing the guided demo.
  - Update the Modules list entries for `src/ui.rs`, `src/seed.rs`, `src/api.rs` (demo route removed), `src/llm.rs` (token usage) and `src/model.rs`/`src/engine.rs` (run timing and usage fields, backward-compatible serde defaults).
  - Update the "Honest limitations" section: token usage is now recorded and shown per run, but streaming and billing/cost estimation are still not modeled; the guided demo is gone and first boot seeds example content; no auth, isolation or egress limitations remain as stated.

- [ ] Update `README.md` to match the shipped product:
  - Status list: add the polish milestones delivered by this playbook (design system and primitives, shell/conversation, ops rail with run metrics, first-run seed, mobile and accessibility) under clear headings or a new status block, keeping the existing M1-M6 history.
  - Quickstart: explain that `cargo run -- serve` now seeds a realistic example workspace on first boot and how to start empty with `--no-seed`; remove any remaining guided-demo wording.
  - Web UI bullets: describe the refined workspace, seeded first-run experience, run trace with elapsed time and token usage, accessibility and mobile support. Keep the Docker and provider sections accurate.

- [ ] Clean up and final verification:
  - Ensure no throwaway scripts, temporary data directories under the repo, or `Working/` scratch artifacts were left behind in the repository; remove any that exist.
  - Re-run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` one last time after the documentation and test edits, and fix anything that fails.
