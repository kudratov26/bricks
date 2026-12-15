# Phase 01: Tokens and Type Foundation

This phase replaces the warm brown/terracotta palette and decorative gradients with a near-neutral dark graphite system, adds spacing, elevation, motion and type tokens, and vendors a real typeface so the UI stops falling back to whatever system font is installed. It is foundation work with an immediately visible result: the running app already looks like a different, more deliberate product when this phase ends. No layout changes yet, so the diff stays reviewable.

## Tasks

- [x] Rewrite the design tokens at the top of `web/app.css` as a neutral graphite dark scale, keeping the existing token names where components already use them:
  - Background ramp (cool/neutral, no brown tint): `--bg: #0a0a0c`, `--bg-soft: #101013`, `--panel: #141417`, `--panel-2: #1a1a1f`, `--panel-3: #222228`, `--line: #2b2b33`, `--line-soft: #1f1f25`
  - Text: `--text: #f2f2f5`, `--muted: #a1a1ad`, `--muted-2: #70707d`, `--cream: #ffffff` (used only where high-contrast emphasis is needed)
  - One restrained cool accent: `--accent: #8ab4ff`, `--accent-soft: #a9c7ff`, `--accent-dim: rgba(138, 180, 255, 0.12)` (replace any terracotta references)
  - Status colors calibrated for the neutral surface: `--green: #6ec999`, `--amber: #e3b341`, `--red: #e56b6f`, `--blue: #8ab4ff` (and their `-dim` variants with low alpha)
  - Add token groups the rest of the playbook will consume: spacing scale (`--space-1: 4px` through `--space-8: 48px`), radius scale (`--radius-sm`, `--radius`, `--radius-lg`, `--radius-pill`), elevation (`--shadow-sm`, `--shadow`, `--shadow-lg`), motion (`--ease`, `--dur-fast: 120ms`, `--dur: 180ms`), and `--focus-ring`
  - Remove the two `radial-gradient(...)` layers from the `body` background in `web/app.css`; the body background is the flat `--bg` token. Also update `<meta name="theme-color">` in `web/index.html` to `#0a0a0c` and update the scrollbar thumb colors to neutral token values.
  - Note (task 1): `web/index.html` already has `theme-color` `#0a0a0c` in the working tree via pre-existing uncommitted icon/UI changes, so it was not bundled into this commit. The font route in `src/ui.rs`/`src/main.rs` and `web/assets/fonts/` are likewise pre-existing uncommitted work left for tasks 3-4.

- [ ] Sweep `web/app.css` for hard-coded colors outside the `:root` block and point them at tokens:
  - Grep for hex values (`grep -nE '#[0-9a-fA-F]{3,8}' web/app.css`) and `rgba(`/`rgb(` outside `:root` (aside from shadows that should use elevation tokens)
  - Replace brown-tinted surfaces in rules such as `.sidebar` (it uses a `linear-gradient` of browns), `.scrim`, modal backdrops, and scrollbar rules with `var(--...)` tokens. Replace surface gradients with flat tokens first; component polish comes in later phases.
  - Keep layout, spacing and sizing unchanged in this task. The only goal is that zero raw color literals remain outside the token block (except transparent/rgba values derived from tokens via `color-mix` or shadow tokens).

- [ ] Vendor a real typeface so the UI no longer silently falls back to Segoe UI or system sans:
  - Download the Inter variable font (woff2, latin) into `web/assets/fonts/inter-variable.woff2`, for example with `curl -fL -o web/assets/fonts/inter-variable.woff2 "https://cdn.jsdelivr.net/fontsource/fonts/inter:vf@latest/latin-wght-normal.woff2"` (any reliable source of Inter variable woff2 is fine; verify the file starts with the bytes `wOF2` using `head -c 4` or `file`).
  - Add an `@font-face` block at the top of `web/app.css` pointing at `/fonts/inter-variable.woff2`, `font-weight: 100 900`, `font-style: normal`, `font-display: swap`, and update `--font` to `"Inter", ui-sans-serif, system-ui, sans-serif`.
  - If the download genuinely cannot complete (no network), keep the existing system stack and add a short comment in `web/app.css` explaining that the vendored font is absent; skip the embedding route task below and note it in the final task summary. Do not link any CDN from HTML or CSS.

- [ ] Embed and serve the vendored font from the Rust binary rather than relying on the filesystem:
  - In `src/ui.rs`, add a `font()` handler that returns `include_bytes!("../web/assets/fonts/inter-variable.woff2")` with `Content-Type: font/woff2` and `Cache-Control: public, max-age=31536000, immutable`. Only add this handler when the font file exists.
  - Register the route in `src/main.rs` next to the existing `/app.css` and `/app.js` routes: `.route("/fonts/inter-variable.woff2", get(bricks::ui::font))`. Use `/fonts/...` rather than `/assets/...` because `/assets` is already served from disk by `ServeDir` and the binary should stay self-contained.
  - Create `tests/ui_assets.rs` with regression tests that read the embedded assets at runtime via `include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/..."))` (or `std::fs::read_to_string`): assert `web/app.css` defines the new `--bg: #0a0a0c` token and contains no `radial-gradient`; assert `web/index.html` has `theme-color` `#0a0a0c`; assert that if `web/assets/fonts/inter-variable.woff2` exists then `web/app.css` contains `@font-face` and `/fonts/inter-variable.woff2`, and `src/ui.rs` references `inter-variable.woff2`.

- [ ] Apply the typography scale in `web/app.css` without changing layout:
  - Define text size tokens (`--text-xs: 12px`, `--text-sm: 13px`, `--text-base: 14px`, `--text-md: 15px`, `--text-lg: 18px`, `--text-xl: 22px`, `--text-2xl: 28px`) and line-height/tracking tokens (`--leading-tight: 1.2`, `--leading: 1.5`, `--tracking-tight: -0.01em`).
  - Set body text to `var(--text-base)` with `var(--leading)` and `font-feature-settings: "cv11", "ss01"` and `font-variant-numeric: tabular-nums` where numbers are displayed in rows (timestamps, counters, run steps). Give headings (`h1`, `h2`, `h3`, `.brand-name`, `.section-label`, modal titles) the tighter tracking and appropriate size tokens. Replace the scattered hard-coded `font-size` values in the stylesheet with the nearest scale token where the change is neutral to layout; leave one-off sizes that would break layout alone.

- [ ] Verify the phase end to end:
  - Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`; fix anything they report.
  - Start the server against a throwaway data directory on a spare port: `cargo run -- serve --port 8791 --data-dir /tmp/bricks-phase1-data &`, then `curl -fsS http://127.0.0.1:8791/healthz`, `curl -fsS http://127.0.0.1:8791/ | grep -o '#0a0a0c'`, `curl -fsS http://127.0.0.1:8791/app.css | grep -n -- '--bg: #0a0a0c'`, and (if the font was vendored) `curl -fsSI http://127.0.0.1:8791/fonts/inter-variable.woff2` to confirm a 200 with `font/woff2`. Stop the server and remove `/tmp/bricks-phase1-data` afterwards.
