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

/// The slice of app.js from `start` up to `end` (both required markers).
fn js_segment(start: &str, end: &str) -> &'static str {
    let from = APP_JS
        .find(start)
        .unwrap_or_else(|| panic!("web/app.js must contain {start}"));
    let to = APP_JS[from..]
        .find(end)
        .unwrap_or_else(|| panic!("web/app.js must contain {end} after {start}"))
        + from;
    &APP_JS[from..to]
}

#[test]
fn activity_panel_groups_runs_by_day_and_shows_elapsed_duration() {
    let activity = js_segment("function renderActivity()", "function workflowCard");
    for fragment in [
        "dayLabel(run.created_at)",
        "activity-day",
        "botAvatar(bot,",
        "statusPill(run.status)",
        "oneLine(run.trigger)",
        "timeAgo(run.created_at)",
        "run.duration_ms != null",
        "formatDuration(run.duration_ms)",
        "run-duration",
    ] {
        assert!(
            activity.contains(fragment),
            "renderActivity must include {fragment} so each run row shows avatar, status, trigger, relative time and elapsed duration"
        );
    }

    // formatDuration renders 1.2s below ten seconds, whole seconds below a
    // minute, and m:ss at or past a minute (59500 keeps a rounded 60s from
    // ever rendering as "60s").
    let duration = js_segment("function formatDuration(ms)", "function timeAgo");
    for fragment in [
        "toFixed(1)",
        "total < 10000",
        "total < 59500",
        "padStart(2,",
    ] {
        assert!(
            duration.contains(fragment),
            "formatDuration must include {fragment}"
        );
    }

    let day = css_rule_block(APP_CSS, ".activity-day {");
    assert!(
        day.contains("text-transform: uppercase"),
        ".activity-day must render as a small uppercase day heading"
    );
    let item = css_rule_block(APP_CSS, ".run-item {");
    assert!(
        item.contains("display: flex"),
        ".run-item must lay avatar, main column and chevron out in a flex row"
    );
    let main = css_rule_block(APP_CSS, ".run-item-main {");
    assert!(
        main.contains("min-width: 0"),
        ".run-item-main must shrink so the one-line trigger can ellipsise"
    );
    let _ = css_rule_block(APP_CSS, ".run-chevron {");
    let _ = css_rule_block(APP_CSS, ".run-list {");
}

#[test]
fn activity_cards_show_busy_states_and_accessible_routine_switch() {
    for fragment in [
        "busyActions: {}",
        "function isActionBusy",
        "function busyAttrs",
        "app.busyActions[key] = true",
        r#"button.setAttribute("aria-busy", "true")"#,
        "runAction(target, () => runRoutine(id))",
        "runAction(target, () => toggleRoutine(id))",
        "runAction(target, () => runWorkflow(id))",
    ] {
        assert!(
            APP_JS.contains(fragment),
            "web/app.js must include {fragment} so routine/workflow actions disable and report busy while in flight"
        );
    }

    // The busy flag lives in app state, not only on the clicked node, so a
    // mid-action refresh re-renders the button still disabled; runAction
    // repaints the rail if its original button was replaced.
    let action = js_segment(
        "function runAction(button, fn)",
        "document.addEventListener",
    );
    assert!(
        action.contains("app.busyActions[key]") && action.contains("renderOps()"),
        "runAction must clear its busy flag and repaint the ops rail when the clicked button was replaced by a refresh"
    );

    let workflow = js_segment("function workflowCard", "function routineCard");
    for fragment in [
        "btn-primary",
        "run-workflow",
        "(workflow.steps || []).length",
        r#"busyAttrs("run-workflow", workflow.id)"#,
    ] {
        assert!(
            workflow.contains(fragment),
            "workflowCard must include {fragment}"
        );
    }

    let routine = js_segment("function routineCard", "function renderTeam");
    for fragment in [
        "toggle-routine",
        r#"role="switch""#,
        "aria-checked=",
        "aria-labelledby=",
        "switch-text",
        "routine.schedule",
        "last run",
        "run-routine",
        r#"busyAttrs("toggle-routine", routine.id)"#,
        r#"busyAttrs("run-routine", routine.id)"#,
    ] {
        assert!(
            routine.contains(fragment),
            "routineCard must include {fragment} so the toggle is an accessible switch with a visible label"
        );
    }

    assert!(
        APP_CSS.contains(".switch:disabled"),
        "web/app.css must dim a disabled routine switch while its toggle is in flight"
    );
    let thumb = css_rule_block(APP_CSS, ".switch-thumb {");
    assert!(
        thumb.contains("position: absolute"),
        ".switch-thumb must be the positioned thumb element"
    );
    assert!(
        !APP_CSS.contains(".switch::after"),
        ".switch must not draw a second thumb via ::after alongside .switch-thumb"
    );
}

#[test]
fn activity_empty_states_use_primitive_without_guided_demo() {
    let activity = js_segment("function renderActivity()", "function workflowCard");
    for fragment in [
        "No runs yet",
        "Mention a bot in a channel to start your first run.",
        "No workflows",
        "Save as workflow",
        "No routines",
        "open-templates",
    ] {
        assert!(
            activity.contains(fragment),
            "renderActivity empty states must include {fragment}"
        );
    }
    assert!(
        !activity.to_lowercase().contains("demo"),
        "renderActivity must not reference the guided demo in its empty states"
    );

    let empty = js_segment("function emptyOps", "function renderReview");
    for fragment in ["empty-state compact", "empty-mark", "empty-actions"] {
        assert!(
            empty.contains(fragment),
            "emptyOps must render the .empty-state primitive fragment {fragment}"
        );
    }
    let mark = css_rule_block(APP_CSS, ".empty-state.compact .empty-mark,");
    assert!(
        mark.contains("width: 36px"),
        "the compact empty mark must be sized down for the ops rail"
    );
}

#[test]
fn run_modal_summary_shows_timing_tokens_and_status() {
    let modal = js_segment(
        "function runModal()",
        "// ----- templates and management modals -----",
    );
    for fragment in [
        "botAvatar(bot,",
        "statusPill(run.status)",
        "oneLine(run.trigger)",
        "run.started_at",
        "run.finished_at",
        "runDurationMs(run)",
        "formatDuration(durationMs)",
        "runDurationMs",
        "prompt +",
        "completion (",
        "<dt>Steps</dt>",
        "tokenSummary",
    ] {
        assert!(
            modal.contains(fragment),
            "runModal summary header must include {fragment}"
        );
    }

    // Tokens render only when the run recorded any usage.
    assert!(
        modal.contains("totalTokens") && modal.contains("? `<div><dt>Tokens</dt>"),
        "runModal must gate the token row on a non-zero total"
    );

    // Legacy runs without duration_ms derive elapsed from the stamps.
    let helper = js_segment("function runDurationMs(run)", "function argumentValue");
    for fragment in ["run.duration_ms", "run.started_at", "run.finished_at"] {
        assert!(
            helper.contains(fragment),
            "runDurationMs must fall back to the start/finish stamps ({fragment})"
        );
    }

    let stats = css_rule_block(APP_CSS, ".run-stats {");
    assert!(
        stats.contains("grid-template-columns: repeat(auto-fit"),
        ".run-stats must lay the summary facts out in a responsive grid"
    );
    let row = css_rule_block(APP_CSS, ".run-stats dd {");
    assert!(
        row.contains("font-variant-numeric: tabular-nums"),
        ".run-stats dd must render timing and token numbers tabular"
    );
}

#[test]
fn run_modal_timeline_uses_kind_icons_and_collapsible_details() {
    let modal = js_segment(
        "function runModal()",
        "// ----- templates and management modals -----",
    );
    for fragment in [
        "traceIcon(event.kind)",
        "timeline-icon",
        "timeline-item",
        "formatDuration(offset)",
        "pretty(event.detail)",
        "No trace yet",
    ] {
        assert!(
            modal.contains(fragment),
            "runModal timeline must include {fragment}"
        );
    }
    assert!(
        APP_JS.contains("workflow_loaded"),
        "trace icons must cover the workflow_loaded trace kind"
    );
    // Details stay collapsed except for error events, which open by default.
    assert!(
        modal.contains("isError ? \"open\" : \"\""),
        "runModal must open timeline details only for error events"
    );
    assert!(
        modal.contains("is-error"),
        "runModal must mark error timeline items so the icon can tint"
    );

    let icon = css_rule_block(APP_CSS, ".timeline-icon {");
    assert!(
        icon.contains("border-radius: 50%") && icon.contains("flex: 0 0 28px"),
        ".timeline-icon must be a fixed-size chip on the timeline rail"
    );
    let main = css_rule_block(APP_CSS, ".timeline-main {");
    assert!(
        main.contains("min-width: 0"),
        ".timeline-main must shrink so timeline rows cannot overflow the modal"
    );
    let pre = css_rule_block(APP_CSS, ".timeline pre {");
    assert!(
        pre.contains("white-space: pre-wrap") && pre.contains("overflow-wrap: anywhere"),
        ".timeline pre must wrap detail JSON instead of scrolling horizontally"
    );
}

#[test]
fn run_modal_tool_calls_match_results_in_order_with_error_labels() {
    let modal = js_segment(
        "function runModal()",
        "// ----- templates and management modals -----",
    );
    for fragment in [
        "humanTool(call.name)",
        "matchToolResult(call)",
        "consumedResults",
        "toolArgumentsRows(call.arguments)",
        "toolOutputIsError(output)",
        "outputIsError ? \"Error\" : \"Result\"",
        "save-workflow",
        "card result-card",
    ] {
        assert!(
            modal.contains(fragment),
            "runModal tool calls must include {fragment}"
        );
    }

    let helpers = js_segment("function toolArgumentsRows(args)", "async function openRun");
    for fragment in ["Object.entries(args)", "ERROR|DENIED", "JSON.parse"] {
        assert!(
            helpers.contains(fragment),
            "run modal tool helpers must include {fragment}"
        );
    }

    let args = css_rule_block(APP_CSS, ".tool-args {");
    assert!(
        args.contains("grid-template-columns: minmax(84px, 180px) 1fr"),
        ".tool-args must render arguments as a key/value grid"
    );
    let result = css_rule_block(APP_CSS, ".tool-result {");
    assert!(
        result.contains("white-space: pre-wrap") && result.contains("overflow-wrap: anywhere"),
        ".tool-result must wrap tool output instead of scrolling horizontally"
    );
    let code = css_rule_block(APP_CSS, ".code-block {");
    assert!(
        code.contains("white-space: pre-wrap") && code.contains("overflow-wrap: anywhere"),
        ".code-block must wrap pretty-printed JSON detail blocks"
    );
    let _ = css_rule_block(APP_CSS, ".card-label {");
    let _ = css_rule_block(APP_CSS, ".result-body {");
    assert!(
        APP_CSS.contains(".tool-output.is-error .tool-result"),
        "web/app.css must tint error tool output"
    );
}
