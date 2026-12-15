use std::path::Path;

const APP_CSS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/app.css"));
const INDEX_HTML: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/index.html"));
const UI_RS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ui.rs"));
const MAIN_RS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/main.rs"));

fn manifest_path(rel: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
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
