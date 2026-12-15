# Phase 02: Component Primitives and Icon Set

This phase turns the 2.5k-line stylesheet into a small set of reusable primitives with complete interaction states, and replaces the mixed glyph and SVG icons with one consistent inline SVG icon set. Every control in the app will then share the same hover, active, focus-visible and disabled behaviour, and the icon language stops looking hand-glued.

<!-- MAESTRO:MODEL tier="low" effort="low" reason="Mostly mechanical markup and CSS class swaps across the existing UI. Low tier is enough once the icon helper and primitive classes are decided. -->

## Tasks

- [x] Create `web/icons.js` with one inline SVG icon set exposed as `window.bricksIcon(name, size = 16)` returning an `<svg>` string:
  - Icons needed across the app (all 24x24 viewBox, 1.5px stroke, `stroke="currentColor"`, `fill="none"`, `aria-hidden="true"`, class `icon`): `plus`, `close`, `menu`, `send`, `check`, `alert`, `clock`, `play`, `trash`, `settings`, `folder`, `file`, `bot`, `team`, `history`, `refresh`, `chevron-right`, `chevron-down`, `chevron-up`, `copy`, `external`, `search`, `mail`, `book`, `spark`, `pause`
  - Escape the name lookup safely (unknown name returns an empty string, never raw HTML injection) and keep the helper dependency-free.
  - Serve it from the binary: add `icons_js()` in `src/ui.rs` using `include_str!("../web/icons.js")` with `Content-Type: text/javascript; charset=utf-8` and `Cache-Control: no-cache`, register `.route("/icons.js", get(bricks::ui::icons_js))` in `src/main.rs`, and add `<script src="/icons.js"></script>` before `<script src="/app.js">` in `web/index.html`.
  - Done (loop 00001): all 26 icons present, verified in Node (unknown/injection/non-string names return `""`); `cargo test` green. Note: the working tree also carries uncommitted markup migration from a prior partial run (tasks below); only the `icons.js` serving slice was committed with this task. The primitives CSS (next task) does not exist yet, so `btn-primary`/`pill-*` classes referenced by that markup are still undefined until then.

- [x] Define the component primitives in a clearly commented "Primitives" section of `web/app.css` using the Phase 01 tokens:
  - Buttons: `.btn` base plus `.btn-primary` (high-contrast neutral or accent), `.btn-secondary`, `.btn-ghost`, `.btn-danger`, and sizes `.btn-sm`; every state present: `:hover`, `:active`, `:focus-visible` (uses `--focus-ring`), `:disabled`/`[aria-disabled="true"]`, and a `.btn[aria-busy="true"]` state
  - Icon button `.icon-btn` with the same states and a fixed square hit area; input controls `.input`, `.select`, `.textarea` with consistent height, border, focus ring and placeholder color
  - `.badge` / `.pill` status primitives (neutral, green, amber, red, blue) replacing the ad-hoc pill rules; `.tabs`/`.tab` with an active indicator; `.card` surface; `.modal` shell pieces (backdrop, panel, header, body, footer); `.toast` with kind variants; `.empty-state` and `.ops-empty` unified into one `.empty-state` pattern
  - Motion uses the `--dur`/`--ease` tokens; add transitions only on background, border-color, color, opacity and transform
  - Done (loop 00001): appended the commented Primitives section at the end of `web/app.css`: `.btn` with `.btn-primary`/`.btn-secondary`/`.btn-ghost`/`.btn-danger`/`.btn-sm` plus legacy `.btn-accent`/`.btn-green`/`.btn-red` aliases, and hover, active, `:focus-visible` (via `--focus-ring`), `:disabled`/`[aria-disabled="true"]` and `[aria-busy="true"]` states; `.icon-btn` (plus `.icon-btn-sm`, `.icon`, `.icon-slot`); `.input`/`.select`/`.textarea` with shared height, border, focus ring and placeholder color; `.pill`/`.badge` in neutral, green, amber, red and blue; `.tabs`/`.tab` with an active indicator; `.card`; modal shell pieces (`.modal-backdrop`, `.modal`, `.modal-head`, `.modal-body`, `.modal-foot`); `.toast` success/error variants plus a `.leaving` state; one unified `.empty-state` pattern with `.compact` and `.ops-empty` kept as its legacy alias; and the `.w-full`/`.mt-1`/`.push-right`/`.stack` utilities. Transitions use only background, border-color, color, opacity and transform on `--dur`/`--ease`, and no hex/`rgba()` literals were added outside `:root` (verified by script). The earlier scattered primitive rules are intentionally left in place for the markup-normalization task below to fold away, as this section coming last makes the new definitions win; the uncommitted markup migration in `web/app.js`/`web/index.html` now has CSS for the primitive classes it references, while its remaining undefined classes (for example `.sr-only`, `.skip-link`) belong to later phases. `cargo fmt --check` clean, `cargo clippy --all-targets -- -D warnings` clean, `cargo test` passes (24 tests); a live smoke check on a throwaway data dir confirmed the served `/app.css` carries `.btn-primary` and 4 `:focus-visible` rules and `/icons.js` still returns 200 `text/javascript`.

- [ ] Replace the glyph icons throughout `web/index.html` and `web/app.js` with `bricksIcon(...)` calls:
  - In `web/index.html`: the mobile close `×`, menu `☰`, both `+` buttons for team/channel/bot, the `＋` in the templates link, and any other text glyph used as an icon. Keep `aria-label` or visible text alongside the icon so every control still has an accessible name.
  - In `web/app.js`: `modalCloseButton()` (`×`), `sectionHead`, `empty-state` marks (`!`, `#`), suggestion/mention affordances, and any glyphs in modal headers or action buttons. Grep for the glyph characters (`×`, `☰`, `＋`, `✕`, `▶`, `⟳`) to make sure none remain as icons.
  - Check `web/assets/*.svg`; keep the three brand SVGs (mark, team icon, bot default) but make sure they read cleanly on the new neutral surfaces, adjusting fills to `currentColor` or neutral tokens where they are brown-tinted.

- [ ] Normalize existing markup in `web/app.js` onto the primitives, removing inline `style="..."` attributes used for layout or color:
  - `modalShell`, `renderModal`, `renderOps`, `emptyOps`, `statusPill`, `toast`, `renderSidebar`, `renderMessages`, and the sidebar/team/header builders should emit primitive classes only.
  - Replace inline styles such as `style="width:100%"`, `style="margin-top:4px"`, `style="margin-right:auto"`, and inline colors with utility classes (`.w-full`, `.mt-1`, `.push-right`, `.stack`) defined in the primitives section.
  - Extension CSS that already exists for `.btn-sm`, `.btn-green`, `.btn-red`, `.btn-accent`, `.btn-ghost` should be folded into the primitive variants so there is one definition per visual variant.

- [ ] Write regression tests in `tests/ui_assets.rs` for the primitives and icon set:
  - `web/icons.js` exists, defines `window.bricksIcon`, and contains every icon name the template needs (check a representative subset such as `plus`, `close`, `menu`, `send`, `check`).
  - `web/index.html` loads `/icons.js` before `/app.js` and no longer contains icon glyphs like `☰` or `＋` inside buttons.
  - `web/app.css` has `:focus-visible` rules, `.btn-primary`, `.icon-btn`, `.empty-state` and `--focus-ring`.
  - `src/ui.rs` references `icons.js` so it is embedded in the binary.

- [ ] Verify the phase end to end:
  - Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`; fix anything reported.
  - Start the server against a throwaway data directory on a spare port (`cargo run -- serve --port 8792 --data-dir /tmp/bricks-phase2-data &`), confirm `curl -fsSI http://127.0.0.1:8792/icons.js` returns 200 with `text/javascript`, confirm `curl -fsS http://127.0.0.1:8792/app.css | grep -c 'focus-visible'` is greater than zero, and confirm `/api/state` still responds. Stop the server and remove the temp data directory.
