# Phase 03: Shell and Conversation Polish

This phase applies the primitives and type system to the workspace shell and the chat experience: the three-column layout, the channel and teammate lists, the conversation stream, and the composer. The goal is a calm, dense, readable workspace with clear hierarchy: navigation recedes, conversation leads, and every message type (user, bot, tool call, run chip, code, mention) has a deliberate treatment.

## Tasks

- [x] Refine the left sidebar (`web/index.html` markup and the sidebar rules in `web/app.css`, rendered by `renderSidebar`, `renderTeamSwitcher` and `renderChannelNav`-related code in `web/app.js`):
  - Brand block: compact mark plus wordmark, tame the subtitle to `--muted-2`, align all heights to the 4px spacing grid
  - Team switcher: restyle the select and `+` button as a single row of primitive controls; team action buttons use `.btn-sm` and quiet styling until hovered
  - Section labels: consistent uppercase or small-caps treatment with `--text-xs` and `--muted-2`, and count badges where useful
  - Channel rows: full-width rows with an 8px/10px radius, active state using `--panel-3` plus `--text`, hover using `--panel-2`, clear focus-visible, truncation for long names, and a muted `#` or icon slot
  - Teammate rows: avatar, name, title or role on a second line with truncation, status dot aligned to the primitives, whole row as a button with hover and active states
  - Sidebar footer: show provider name and live-connection status legibly using the status tokens, no decorative styling
  - Done (loop 00001): brand mark is now 36px on the 4px grid with the decorative glow removed, subtitle set to `--muted-2` at `--text-xs`, and name/subtitle truncate; the team switcher select now defers to the `.select` primitive at the same 32px height as the `+` `.icon-btn`, and team action buttons (already `.btn-sm`) sit transparent and `--muted-2` until hovered, with Delete team only turning red on hover; section labels move to `--text-xs`/`--muted-2` uppercase and Channels/Teammates gain `.section-count` badges updated in `renderSidebar` (hidden at zero); channel rows are full-width 36px rows with 8px radius, `--panel-2` hover, `--panel-3` plus `--text` active, a `--focus-ring` focus-visible state, a muted `#` slot, and a truncating `.channel-name` (the class had no CSS before); teammate rows are whole-row buttons with `--panel-2` hover and `--panel-3` `:active`/`.active`, block-level truncating name/title lines, and an 8px status dot with no glow plus the previously missing `.online-dot.off` muted state (disabled bots rendered green before); the footer now styles `.foot-status` explicitly (green dot for Live, amber dot and text for Polling, previously unstyled and always green) at `--text-xs` with no decorative shadow. Also fixed `.sidebar-link span` painting the "Install from templates" label accent by scoping the accent to `.icon-slot`. Verified: `node --check web/app.js`, `cargo test --test ui_assets` (8 passed), and a live smoke on a throwaway data dir (port 8793, removed afterwards) returned 200 for `/`, served `/app.css` containing the new sidebar rules, both count badge ids in the HTML, and JSON from `/api/state`. Pre-existing dead CSS left untouched (out of scope): `.demo-cta*`, `.mini-btn`, and `.sidebar-foot code` have no markup.

- [ ] Refine the chat header and message stream (`renderHeader`, `runChip`, `renderMessages`, `renderMarkdown` in `web/app.js` and the `.chat-head`, `.messages`, message rules in `web/app.css`):
  - Header: channel name in `--text-lg` with tight tracking, purpose in `--muted`, member avatars/names in a subtle row, Live pill using a status token with a restrained dot, mobile buttons using `.icon-btn`
  - Messages: cap readable measure (around 72ch for body text), group consecutive messages from the same author (hide repeated avatar/name, tighten vertical gap), show day dividers using `dayLabel` (already in `app.js`), align avatars to the first line, and keep user vs bot messages visually distinct through surface and alignment rather than loud color
  - Markdown-lite output: clean paragraph spacing, list indentation, inline code chips, block code blocks in `--mono` on `--panel-2` with horizontal scroll, links in `--accent-soft` with hover underline, and `@mention` chips using the accent dim token
  - Run chips (`runChip`) and tool-call cards: show status, tool label and a compact duration/steps summary once available, with clear pending/running/completed/failed styling. Keep the existing click-to-open-run behaviour.

- [ ] Polish the composer footer (`web/index.html` composer markup, `.composer-wrap`, `.composer`, `.mention-bar`, `.typing-bar` in `web/app.css`, and `renderMentions`, `resizeComposer`, `sendMessage` in `web/app.js`):
  - Input surface: elevated panel with a 1px border, focus-within ring using `--focus-ring`, comfortable padding, auto-growing textarea, disabled send button state when the input is empty
  - Mention autocomplete: a clean anchored popover using the elevated surface tokens, keyboard-highlighted suggestion row, bot name plus title and a compact hint for `@`
  - Send button: accent or neutral primary with icon, keyboard hint (`↵`) styled subtly on desktop and hidden on coarse pointers
  - Typing indicator (`typing-bar`): subtle inline indicator that does not shift the composer layout
  - Copy: keep it plain and specific. The hint under the composer should say what happens in one short line (bots respond when mentioned; actions that need approval pause for a person), not marketing copy.

- [ ] Refine the main-area states rendered in `web/app.js`:
  - Loading state: a quiet centered loading row or skeleton that matches the shell instead of the raw "Connecting to the workspace…" text box
  - Connection error state: clear title, one-line reason, a Retry button wired to `refresh()`
  - Empty channel: centered `.empty-state` explaining bots only respond when mentioned, with a button that inserts an `@` mention into the composer
  - No-results / empty activity lists: consistent `.empty-state` treatment already covered by the primitive

- [ ] Write regression tests in `tests/ui_assets.rs` covering this phase's structural guarantees:
  - `web/app.css` defines the readable-measure style and the composer focus-within state
  - `web/app.js` still renders all message kinds safely (the existing escaping helpers `esc`/`renderMarkdown` are used; add a test that `renderMarkdown` output is escaped by checking the source keeps `esc(` usage before inline replacements, or leave JS behaviour to manual smoke and limit Rust tests to asset presence)
  - Keep the tests that check asset presence and tokens from earlier phases green

- [ ] Verify the phase end to end:
  - Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`; fix anything reported.
  - Start the server against a throwaway data directory on a spare port (`cargo run -- serve --port 8793 --data-dir /tmp/bricks-phase3-data &`), confirm `/`, `/app.css` and `/app.js` return 200, confirm the served `app.css` contains the composer focus-within rule, confirm `/api/state` returns JSON, then stop the server and remove the temp directory.
