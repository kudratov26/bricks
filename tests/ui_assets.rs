use std::path::Path;

const APP_CSS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/app.css"));
const APP_JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/app.js"));
const ICONS_JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/icons.js"));
const INDEX_HTML: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/index.html"));
const UI_RS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ui.rs"));
const MAIN_RS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/main.rs"));

fn manifest_path(rel: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

/// The rule block starting at `selector`, up to its closing brace.
fn css_rule_block<'a>(css: &'a str, selector: &str) -> &'a str {
    let Some(start) = css.find(selector) else {
        panic!("web/app.css must define a rule for {selector}");
    };
    let rest = &css[start..];
    let Some(end) = rest.find('}') else {
        panic!("web/app.css rule for {selector} must close with a brace");
    };
    &rest[..end]
}

#[test]
fn app_css_uses_graphite_bg_and_no_radial_gradient() {
    assert!(
        APP_CSS.contains("--bg: #0a0a0c"),
        "web/app.css must define the graphite --bg token"
    );
    assert!(
        !APP_CSS.contains("radial-gradient"),
        "web/app.css must not layer radial gradients over the flat --bg background"
    );
}

#[test]
fn index_html_theme_color_matches_bg_token() {
    assert!(
        INDEX_HTML.contains(r##"<meta name="theme-color" content="#0a0a0c">"##),
        "web/index.html theme-color must match the --bg token"
    );
}

#[test]
fn app_css_defines_and_applies_typography_scale() {
    for token in [
        "--text-xs: 12px",
        "--text-sm: 13px",
        "--text-base: 14px",
        "--text-md: 15px",
        "--text-lg: 18px",
        "--text-xl: 22px",
        "--text-2xl: 28px",
        "--leading-tight: 1.2",
        "--leading: 1.5",
        "--tracking-tight: -0.01em",
    ] {
        assert!(
            APP_CSS.contains(token),
            "web/app.css must define the {token} token"
        );
    }
    assert!(
        APP_CSS.contains("font-size: var(--text-base)"),
        "body text must use the --text-base token"
    );
    assert!(
        APP_CSS.contains("line-height: var(--leading)"),
        "body text must use the --leading token"
    );
    assert!(
        APP_CSS.contains(r#"font-feature-settings: "cv11", "ss01""#),
        "body must enable the Inter cv11/ss01 features"
    );
    assert!(
        APP_CSS.contains("font-size: var(--text-lg)")
            && APP_CSS.contains("letter-spacing: var(--tracking-tight)"),
        "headings must use size tokens with the tight tracking token"
    );
    let tabular = APP_CSS
        .matches("font-variant-numeric: tabular-nums")
        .count();
    assert!(
        tabular >= 10,
        "numeric rows (timestamps, counters, run steps) must use tabular-nums, found {tabular}"
    );
}

#[test]
fn vendored_font_is_embedded_and_served_when_present() {
    let font_path = manifest_path("web/assets/fonts/inter-variable.woff2");
    if !font_path.exists() {
        return;
    }

    assert!(
        APP_CSS.contains("@font-face"),
        "web/app.css must declare @font-face for the vendored font"
    );
    assert!(
        APP_CSS.contains("/fonts/inter-variable.woff2"),
        "web/app.css @font-face must load the font from /fonts/inter-variable.woff2"
    );
    assert!(
        UI_RS.contains("inter-variable.woff2"),
        "src/ui.rs must embed the vendored font via include_bytes!"
    );
    assert!(
        MAIN_RS.contains(r#".route("/fonts/inter-variable.woff2", get(bricks::ui::font))"#),
        "src/main.rs must register the /fonts/inter-variable.woff2 route"
    );

    let bytes = std::fs::read(&font_path).expect("vendored font should be readable");
    assert!(
        bytes.starts_with(b"wOF2"),
        "vendored font should be a real woff2 file"
    );
}

#[test]
fn icons_js_is_present_and_defines_the_icon_set() {
    assert!(
        manifest_path("web/icons.js").exists(),
        "web/icons.js must exist"
    );
    assert!(
        ICONS_JS.contains("window.bricksIcon"),
        "web/icons.js must define window.bricksIcon"
    );
    // Every name the template and app.js can request (the representative
    // subset plus, close, menu, send and check is part of this list).
    // Hyphenated names are quoted keys in the lookup object.
    for name in [
        "plus",
        "close",
        "menu",
        "send",
        "check",
        "alert",
        "clock",
        "play",
        "trash",
        "settings",
        "folder",
        "file",
        "bot",
        "team",
        "history",
        "refresh",
        "chevron-right",
        "chevron-down",
        "chevron-up",
        "copy",
        "external",
        "search",
        "mail",
        "book",
        "spark",
        "pause",
    ] {
        assert!(
            ICONS_JS.contains(&format!("{name}:")) || ICONS_JS.contains(&format!("\"{name}\":")),
            "web/icons.js must define the {name} icon"
        );
    }
    for fragment in [
        r#"viewBox="0 0 24 24""#,
        r#"stroke="currentColor""#,
        r#"stroke-width="1.5""#,
        r#"aria-hidden="true""#,
    ] {
        assert!(
            ICONS_JS.contains(fragment),
            "web/icons.js icon markup must include {fragment}"
        );
    }
}

#[test]
fn index_html_loads_icons_js_before_app_js_without_icon_glyphs() {
    let icons_pos = INDEX_HTML
        .find(r#"<script src="/icons.js"></script>"#)
        .expect("web/index.html must load /icons.js");
    let app_pos = INDEX_HTML
        .find(r#"<script src="/app.js"></script>"#)
        .expect("web/index.html must load /app.js");
    assert!(
        icons_pos < app_pos,
        "web/index.html must load /icons.js before /app.js so bricksIcon is defined"
    );
    for glyph in ["☰", "＋", "×", "✕"] {
        assert!(
            !INDEX_HTML.contains(glyph),
            "web/index.html must not use the {glyph} glyph as an icon"
        );
    }
}

#[test]
fn app_css_defines_primitives_and_focus_ring() {
    for selector in [
        ":focus-visible",
        ".btn-primary",
        ".icon-btn",
        ".empty-state",
        "--focus-ring",
    ] {
        assert!(
            APP_CSS.contains(selector),
            "web/app.css must define {selector}"
        );
    }
    assert!(
        APP_CSS.contains("box-shadow: var(--focus-ring)"),
        "web/app.css primitives must apply the --focus-ring token on focus"
    );
}

#[test]
fn ui_rs_embeds_icons_js_and_main_rs_serves_it() {
    assert!(
        UI_RS.contains(r#"include_str!("../web/icons.js")"#),
        "src/ui.rs must embed web/icons.js via include_str! so it is served from the binary"
    );
    assert!(
        MAIN_RS.contains(r#".route("/icons.js", get(bricks::ui::icons_js))"#),
        "src/main.rs must register the /icons.js route"
    );
}

#[test]
fn app_css_defines_readable_measure_for_message_text() {
    assert!(
        APP_CSS.contains("--measure: 72ch"),
        "web/app.css must define the --measure readable-measure token"
    );
    let block = css_rule_block(APP_CSS, ".message-text {");
    assert!(
        block.contains("max-width: var(--measure)"),
        ".message-text must cap its width at var(--measure)"
    );
}

#[test]
fn app_css_composer_focus_within_uses_focus_ring() {
    let block = css_rule_block(APP_CSS, ".composer:focus-within");
    assert!(
        block.contains("box-shadow: var(--focus-ring)"),
        ".composer:focus-within must apply the --focus-ring token"
    );
}

#[test]
fn app_js_escapes_markdown_before_inline_replacements() {
    assert!(
        APP_JS.contains("function esc(value)"),
        "web/app.js must define the esc() escaping helper"
    );
    let start = APP_JS
        .find("function inlineMarkdown(raw)")
        .expect("web/app.js must define inlineMarkdown");
    let end = APP_JS[start..]
        .find("function renderMarkdown(raw)")
        .expect("web/app.js must define renderMarkdown after inlineMarkdown")
        + start;
    let inline = &APP_JS[start..end];
    let esc_pos = inline
        .find("let text = esc(raw);")
        .expect("inlineMarkdown must escape the raw text before inline replacements");
    let replace_pos = inline
        .find(".replace(")
        .expect("inlineMarkdown must apply inline replacements after escaping");
    assert!(
        esc_pos < replace_pos,
        "inlineMarkdown must run esc(raw) before any inline replacement so user HTML cannot become markup"
    );
    assert!(
        APP_JS.contains(r##"esc(code.join("\n"))"##),
        "renderMarkdown must escape fenced code block contents"
    );
    assert!(
        APP_JS.contains("${renderMarkdown(message.text)}"),
        "messages must render their text through renderMarkdown"
    );
    assert!(
        !APP_JS.contains("${message.text}"),
        "messages must never interpolate raw message text into HTML"
    );
}
