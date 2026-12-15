# Phase 06: Mobile and Accessibility

This phase makes the polished workspace usable on a phone and with a keyboard or screen reader. It covers the responsive drawer behaviour, touch target sizes, keyboard navigation and focus management, semantic landmarks and ARIA states, reduced-motion support, and automated contrast checks against the design tokens.

## Tasks

- [x] Finish the responsive shell in `web/app.css` and the panel actions in `web/app.js` (`bind`, the `open-sidebar`, `close-panels`, `toggle-ops` branches):
  - Verify all three breakpoints (wide desktop, tablet, phone) from the existing media queries still hold after the redesign; adjust widths, paddings and the 388px operations rail so the conversation keeps a usable measure.
  - Sidebar and ops rail become drawers under the mobile breakpoint: opening one closes the other, opening sets `aria-expanded` on its toggle and `inert` or `aria-hidden` on the content behind the scrim, Escape closes the open drawer, and body scroll is restored when it closes. The scrim closes whichever drawer is open.
  - Touch targets are at least 44x44 CSS pixels on coarse pointers (`@media (pointer: coarse)`), including icon buttons, channel rows, teammate rows, tabs and composer controls. Hide keyboard-only hints such as the `↵` hint on coarse pointers.
  - Handle the mobile viewport safely: `100dvh` already in use, add safe-area insets for the composer and drawers (`env(safe-area-inset-bottom)`), and make sure the composer is not covered by the on-screen keyboard by keeping it in normal layout flow.

  Completion note (run 00001): the three breakpoints (1180/820/560), the 388px ops rail (drawer width aligned from 390px to 388px), mutual-exclusion drawers with `aria-expanded` toggles, `inert`/`aria-hidden` behind the scrim, Escape-to-close and scrim-to-close were already in place from earlier phases. Added: the missing `body.drawer-open` scroll-lock rule (class was toggled but undefined), a 44px `@media (pointer: coarse)` target block at the end of `web/app.css` (icon buttons, channel/teammate rows, tabs, composer controls, switch; the inline run chip is the one exception, reachable as a full-width Activity row), `--safe-bottom/left/right` tokens wired into the composer, both drawers and toasts, drawer focus move-in/return in `setDrawer`, and resize cleanup in `bind` so a drawer opened at phone width cannot leave the main column inert after growing past 1180px. Regression tests in `tests/ui_assets.rs` (`responsive_shell_keeps_three_breakpoints_and_drawer_scrim`, `coarse_pointers_get_44px_targets_and_no_keyboard_hints`, `safe_area_insets_guard_composer_drawers_and_toasts`). Verified with `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, full `cargo test`, and a live smoke on port 8796 (all assets 200, new rules served); throwaway data dir removed.

- [ ] Add keyboard navigation and focus management in `web/app.js`:
  - Modal focus trap: when a modal opens, move focus to the first focusable element or the modal container; Tab and Shift+Tab cycle inside the modal; Escape closes it; closing returns focus to the element that opened it. Reuse one helper for every modal opened via `openModal`.
  - Operations tabs (`Review`, `Activity`, `Team`): implement the WAI-ARIA tabs pattern with roles `tablist`, `tab`, `tabpanel`, `aria-selected`, `aria-controls`, roving `tabindex`, and Left/Right arrow key navigation.
  - Mention autocomplete (`renderMentions` and its keydown handling): arrow keys move the active suggestion, Enter selects it, Escape dismisses the popup, and the active suggestion is communicated via `aria-activedescendant` or `aria-selected`.
  - Channel and teammate lists are reachable and operable by keyboard with visible focus; Enter or Space activates the row. Restore focus to the same row or a sensible neighbour after re-renders where practical.

- [ ] Improve semantic structure and ARIA across `web/index.html` and `web/app.js`:
  - Use landmark elements or roles: `<aside>`/`nav` for sidebar (`aria-label="Workspace"`), `<main>` for conversation, `<aside aria-label="Operations">` for the ops rail, `<form>` with a label for the composer.
  - Channel rows carry `aria-current="true"` when active; the active sidebar tab and ops tab carry `aria-selected`.
  - Every icon-only button has an accessible name via `aria-label` or visible text; decorative SVGs have `aria-hidden="true"`; the brand mark has a proper label or alt.
  - Modals use `role="dialog"`, `aria-modal="true"`, and `aria-labelledby` pointing at the modal title. Toasts stay in the `aria-live="polite"` region and error toasts use an assertive or alert role where appropriate.
  - Message stream keeps `aria-live="polite"` but marks its role as `log` where supported; the typing indicator is visually subtle and announced once, not on every re-render.

- [ ] Enforce contrast, motion preferences and token hygiene with automated checks:
  - Verify the text tokens against their surfaces: `--text` on `--bg`, `--panel`, `--panel-2` must be at least 7:1; `--muted` and `--muted-2` on those surfaces at least 4.5:1 (adjust the token values in `web/app.css` if any pair fails); status colors (`--green`, `--amber`, `--red`, `--blue`) used for text or icons at least 4.5:1 on panels, or only used as fills with a dark text token.
  - Add a Rust test in `tests/ui_assets.rs` that parses the hex token values from `web/app.css` and computes the WCAG contrast ratio of those pairs, asserting the thresholds above. Also assert accent/status token pairs used as text pass for the surfaces they sit on.
  - Add `@media (prefers-reduced-motion: reduce)` in `web/app.css` that removes or shortens transitions and animations (set durations to `0.01ms` or `none`) while keeping state changes visible.
  - Confirm every interactive element has a `:focus-visible` outline using `--focus-ring` with an offset and that `outline: none` never appears without a replacement focus style.

- [ ] Add accessibility asset regression tests to `tests/ui_assets.rs`:
  - Assert `web/index.html` contains the landmarks/aria labels, the ops tabs have `role="tablist"`, modal markup is generated with `role="dialog"` and `aria-modal` in `web/app.js`, and `web/app.css` contains `prefers-reduced-motion` and `pointer: coarse` rules.

- [ ] Verify the phase end to end:
  - Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`; fix anything reported.
  - Start the server against a throwaway data directory on a spare port (`cargo run -- serve --port 8796 --data-dir /tmp/bricks-phase6-data &`), confirm `/`, `/app.css`, `/app.js`, `/icons.js` and `/api/state` respond, then stop the server and remove the temp directory.
