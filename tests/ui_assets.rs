use std::path::Path;

const APP_CSS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/app.css"));
const APP_JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/app.js"));
const ICONS_JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/icons.js"));
const INDEX_HTML: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/index.html"));
const UI_RS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/ui.rs"));
const MAIN_RS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/main.rs"));
const API_RS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/api.rs"));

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

#[test]
fn review_approvals_lead_with_tool_bot_trigger_and_busy_decisions() {
    let preview = js_segment(
        "function approvalPreview(approval)",
        "function approvalCard",
    );
    for fragment in [
        "clip(oneLine(args.to || \"Not set\"), 120)",
        "clip(oneLine(args.subject || \"Not set\"), 120)",
        "clip(args.body || \"\", 240)",
        "clip(args.command || \"\", 240)",
        "clip(args.url || \"\", 240)",
        "clip(args.task || \"\", 240)",
        "toolArgumentsRows(args)",
        "approval-args",
        "No arguments",
    ] {
        assert!(
            preview.contains(fragment),
            "approvalPreview must include {fragment} so the rail preview stays compact"
        );
    }

    let card = js_segment("function approvalCard(approval)", "function learningCard");
    for fragment in [
        "const toolLabel = humanTool(approval.tool);",
        "const trigger = oneLine(run?.trigger || \"\");",
        "botAvatar(bot,",
        "statusPill(\"waiting_approval\")",
        "approval-reason",
        "${esc(approval.reason)}",
        "approval-trigger",
        "clip(trigger, 80)",
        "From run",
        "<span class=\"card-label\">Preview</span>",
        "approvalPreview(approval)",
        "push-right",
        "data-action=\"open-run\"",
        "Trace</button>",
        "class=\"btn btn-sm btn-secondary\" data-action=\"reject\"",
        "class=\"btn btn-sm btn-primary\" data-action=\"approve\"",
        "aria-label=\"Approve ${esc(toolLabel)} from",
        "aria-label=\"Reject ${esc(toolLabel)} from ${esc(botName)}\"",
        "isActionBusy(\"approve\", approval.id)",
        "isActionBusy(\"reject\", approval.id)",
        "'disabled aria-busy=\"true\"'",
        "\"Rejecting…\"",
        "\"Approving…\"",
    ] {
        assert!(
            card.contains(fragment),
            "approvalCard must include {fragment} so it leads with tool, bot and trigger and differentiates Reject/Approve"
        );
    }
    // Trace sits before the decision pair so the group reads as one row.
    let trace = card.find("data-action=\"open-run\"").expect("trace action");
    let reject = card.find("data-action=\"reject\"").expect("reject action");
    let approve = card
        .find("data-action=\"approve\"")
        .expect("approve action");
    assert!(
        trace < reject && reject < approve,
        "approvalCard must place Trace before Reject and Approve"
    );

    let reason = css_rule_block(APP_CSS, ".approval-reason {");
    assert!(
        reason.contains("color: var(--text)") && reason.contains("overflow-wrap: anywhere"),
        ".approval-reason must lead the card in body text that wraps"
    );
    let trigger = css_rule_block(APP_CSS, ".approval-trigger {");
    assert!(
        trigger.contains("overflow-wrap: anywhere"),
        ".approval-trigger must wrap the run trigger instead of overflowing the rail"
    );
    let preview_css = css_rule_block(APP_CSS, ".approval-preview {");
    assert!(
        preview_css.contains("margin-top: 8px"),
        ".approval-preview must space the labelled preview under the trigger"
    );
    let actions = css_rule_block(APP_CSS, ".approval-actions {");
    assert!(
        actions.contains("align-items: center"),
        ".approval-actions must centre the Trace and decision buttons on one row"
    );
    let arg = css_rule_block(APP_CSS, ".arg-block {");
    assert!(
        arg.contains("overflow-wrap: anywhere"),
        ".arg-block must wrap compact preview text instead of scrolling the rail sideways"
    );
}

#[test]
fn review_learnings_and_outbox_lead_with_text_and_simulated_note() {
    let review = js_segment("function renderReview()", "function approvalPreview");
    for fragment in [
        "\"check\"",
        "\"book\"",
        "\"mail\"",
        "Delivery is simulated and local to this workspace; nothing leaves this machine.",
        "outbox-recipient",
        "To: ${esc(item.to)}",
        "item.subject",
        "item.status === \"sent\" ? \"green\" : \"neutral\"",
        "\"Sent\" : \"Pending\"",
        "delivery is simulated and local",
    ] {
        assert!(
            review.contains(fragment),
            "renderReview must include {fragment} so the outbox lists recipient, subject and status with the simulated-local note"
        );
    }

    let learning = js_segment("function learningCard", "function renderActivity");
    for fragment in [
        "Proposed learning",
        "learning-text",
        "learning-meta-text",
        "${esc(learning.text)}",
        "@${esc(bot.handle)}",
        "Approving shares this learning with the team.",
        "data-action=\"reject-learning\"",
        "data-action=\"approve-learning\"",
        "Add to memory",
        "aria-label=\"Dismiss learning from ${esc(",
        "aria-label=\"Add learning from ${esc(",
        "isActionBusy(\"approve-learning\", learning.id)",
        "isActionBusy(\"reject-learning\", learning.id)",
        "\"Dismissing…\"",
        "\"Adding…\"",
    ] {
        assert!(
            learning.contains(fragment),
            "learningCard must include {fragment} so proposed text and bot lead and approving explains team sharing"
        );
    }
    // Proposed text renders before the bot meta and the explanation.
    let text = learning.find("learning.text").expect("learning text");
    let note = learning
        .find("Approving shares this learning")
        .expect("sharing note");
    assert!(
        text < note,
        "learningCard must show the proposed text before the sharing explanation"
    );

    let text_css = css_rule_block(APP_CSS, ".learning-text {");
    assert!(
        text_css.contains("color: var(--text)") && text_css.contains("overflow-wrap: anywhere"),
        ".learning-text must render the proposed learning as wrapping lead text"
    );
    let meta = css_rule_block(APP_CSS, ".learning-meta {");
    assert!(
        meta.contains("display: flex"),
        ".learning-meta must lay the proposing bot out under the proposed text"
    );
    let _ = css_rule_block(APP_CSS, ".card-note {");
    let note_css = css_rule_block(APP_CSS, ".outbox-note {");
    assert!(
        note_css.contains("display: flex"),
        ".outbox-note must lay the simulated-delivery note out with its icon"
    );
    let icon_css = css_rule_block(APP_CSS, ".outbox-icon {");
    assert!(
        icon_css.contains("flex: none"),
        ".outbox-icon must stay a fixed chip beside each simulated email"
    );
    let item = css_rule_block(APP_CSS, ".outbox-item {");
    assert!(
        item.contains("align-items: flex-start"),
        ".outbox-item must top-align icon, recipient/subject and status pill"
    );
}

#[test]
fn team_panel_bot_cards_show_identity_badge_actions_and_template_entry() {
    let team = js_segment("function renderTeam()", "// ---------- modals ----------");
    for fragment in [
        "botAvatar(bot,",
        "title=\"${esc(bot.name)}\"",
        "@${esc(bot.handle)}",
        "esc(bot.title)",
        "bot.enabled ? \"Enabled\" : \"Disabled\"",
        "is-disabled",
        "data-action=\"open-bot\"",
        "data-tab=\"automation\"",
        "Run / automation",
        "aria-label=\"Open ${esc(bot.name)}\"",
        "Open run and automation for ${esc(",
        "No teammates yet",
        "\"team\"",
        "data-action=\"create-bot\"",
        "data-action=\"open-templates\"",
        "btn btn-primary w-full",
        "Install a template",
    ] {
        assert!(
            team.contains(fragment),
            "renderTeam must include {fragment} so bot cards show avatar, name, handle, title, badge, quick actions and the template entry point"
        );
    }

    let card = css_rule_block(APP_CSS, ".team-card {");
    assert!(
        card.contains("flex-direction: column"),
        ".team-card must stack top, counts and actions in a column inside the rail"
    );
    let top = css_rule_block(APP_CSS, ".team-card-top {");
    assert!(
        top.contains("display: flex"),
        ".team-card-top must lay avatar, identity and badge out in a row"
    );
    let name = css_rule_block(APP_CSS, ".team-card-name {");
    assert!(
        name.contains("text-overflow: ellipsis"),
        ".team-card-name must ellipsise instead of pushing the badge out"
    );
    let title = css_rule_block(APP_CSS, ".team-card-title {");
    assert!(
        title.contains("text-overflow: ellipsis"),
        ".team-card-title must ellipsise the @handle and title line"
    );
    let foot = css_rule_block(APP_CSS, ".team-card-foot {");
    assert!(
        foot.contains("flex-wrap: wrap"),
        ".team-card-foot must wrap its count pills inside the rail"
    );
    assert!(
        APP_CSS.contains(".team-card.is-disabled"),
        "web/app.css must mark disabled bot cards so the badge reads at a glance"
    );
}

#[test]
fn first_run_empty_states_show_welcome_and_channel_actions() {
    let welcome = js_segment("function renderWelcome(list)", "function renderMessages()");
    for fragment in [
        r#"class="empty-state welcome-panel""#,
        r#"class="empty-mark welcome-mark""#,
        "Welcome to Bricks",
        "Bricks gives AI teammates their own computers, tools, and approval gates, so they can work in channels while you stay in control.",
        r#"data-action="open-templates""#,
        r#"data-action="create-bot""#,
        r#"data-action="create-team""#,
        "Install a template",
        "Create a bot",
        "Create a team",
    ] {
        assert!(
            welcome.contains(fragment),
            "renderWelcome must include {fragment} so a genuinely empty workspace gets the product name, one sentence and the three direct actions"
        );
    }
    assert!(
        !welcome.to_lowercase().contains("demo") && !welcome.contains("modal"),
        "renderWelcome must be a calm inline panel, with no guided demo and no modal"
    );

    // The welcome panel is only for a workspace with no team, channel or bot;
    // anything else falls through to the no-channels empty state.
    assert!(
        APP_JS.contains("!teams().length && !bots().length && !channels().length"),
        "renderMessages must gate the welcome panel on a workspace with no team, channel or bot"
    );
    let messages = js_segment("function renderMessages()", "function suggestionsFor");
    for fragment in [
        "No channels yet",
        "empty-state",
        r#"data-action="create-channel""#,
        r#"data-action="create-team""#,
        r#"data-action="open-templates""#,
    ] {
        assert!(
            messages.contains(fragment),
            "the no-channel main empty state must include {fragment} so a team without channels stays actionable"
        );
    }
    let sidebar = js_segment("function renderSidebar()", "function renderSidebarFooter()");
    for fragment in [
        "empty-state compact sidebar-empty",
        "No channels yet.",
        r#"data-action="create-channel""#,
        r#"data-action="create-team""#,
    ] {
        assert!(
            sidebar.contains(fragment),
            "the sidebar no-channel empty state must include {fragment} on the .empty-state primitive"
        );
    }

    // No channel selected means nowhere to send: the composer parks instead
    // of silently swallowing keystrokes.
    let composer = js_segment("function syncComposerState()", "function renderHeader()");
    for fragment in [
        "input.disabled = !channel",
        "currentChannel()",
        "Create a channel to start messaging",
        "Create a team to get started",
    ] {
        assert!(
            composer.contains(fragment),
            "syncComposerState must include {fragment} so the composer is parked while no channel is selected"
        );
    }
    let send = js_segment("function updateSendButton()", "function insertMention");
    assert!(
        send.contains("!currentChannel()"),
        "updateSendButton must keep Send disabled while no channel is selected"
    );

    // The Phase 03 connecting and error states stay intact.
    assert!(
        INDEX_HTML.contains("loading-state") && INDEX_HTML.contains("Connecting to the workspace"),
        "index.html must keep the connecting state"
    );
    assert!(
        APP_JS.contains("function loadingState(text)")
            && APP_JS.contains("error-state")
            && APP_JS.contains("Could not load the workspace"),
        "app.js must keep the loading and error states alongside the first-run states"
    );

    let panel = css_rule_block(APP_CSS, ".welcome-panel {");
    assert!(
        panel.contains("max-width: 520px"),
        ".welcome-panel must cap its width as a centered panel in the main area"
    );
    let mark = css_rule_block(APP_CSS, ".welcome-mark img {");
    assert!(
        mark.contains("width: 100%") && mark.contains("height: 100%"),
        ".welcome-mark img must fill the mark box instead of rendering at intrinsic size"
    );
    let actions = css_rule_block(APP_CSS, ".welcome-actions {");
    assert!(
        actions.contains("display: flex")
            && actions.contains("flex-wrap: wrap")
            && actions.contains("justify-content: center"),
        ".welcome-actions must lay the three direct actions out as a centered wrapping row"
    );
    let parked = css_rule_block(APP_CSS, ".composer textarea:disabled {");
    assert!(
        parked.contains("cursor: not-allowed"),
        ".composer textarea:disabled must signal that the parked composer takes no input"
    );
}

#[test]
fn web_ui_and_api_have_no_guided_demo_surface() {
    for (name, source) in [("web/app.js", APP_JS), ("web/index.html", INDEX_HTML)] {
        for identifier in ["demoModal", "open-demo", "Guided demo", "Run demo"] {
            assert!(
                !source.contains(identifier),
                "{name} must not contain the guided-demo identifier {identifier:?}"
            );
        }
    }
    assert!(
        !API_RS.contains("/api/demo/run"),
        "src/api.rs must no longer route /api/demo/run"
    );
    assert!(
        !API_RS.contains("run_demo"),
        "src/api.rs must no longer define the demo run handler"
    );
}

#[test]
fn responsive_shell_keeps_three_breakpoints_and_drawer_scrim() {
    for fragment in [
        "grid-template-columns: 264px minmax(0, 1fr) 388px",
        "@media (max-width: 1180px)",
        "@media (max-width: 820px)",
        "@media (max-width: 560px)",
        "width: min(388px, 92vw)",
        "width: min(280px, 88vw)",
        ".app.ops-open .ops",
        ".app.sidebar-open .sidebar",
        ".app.ops-open .scrim",
        ".app.sidebar-open .scrim",
        "height: 100dvh",
        "body.drawer-open",
    ] {
        assert!(
            APP_CSS.contains(fragment),
            "web/app.css must include {fragment} so the wide, tablet and phone breakpoints and the drawer slide-ins hold"
        );
    }
    assert!(
        INDEX_HTML.contains(r##"id="scrim" data-action="close-panels""##),
        "web/index.html scrim must carry the close-panels action so tapping it closes whichever drawer is open"
    );
    let drawer = js_segment("function setDrawer(name)", "function closeDrawers()");
    for fragment in [
        r#"classList.toggle("sidebar-open", sidebarOpen)"#,
        r#"classList.toggle("ops-open", opsOpen)"#,
        r#"classList.toggle("drawer-open""#,
        r#"openSidebar.setAttribute("aria-expanded", String(sidebarOpen))"#,
        r#"toggleOps.setAttribute("aria-expanded", String(opsOpen))"#,
        r#"setAttribute("inert", "")"#,
        r#"setAttribute("aria-hidden", "true")"#,
        "app.drawerReturnFocus",
    ] {
        assert!(
            drawer.contains(fragment),
            "setDrawer must include {fragment} so opening one drawer closes the other, reports both toggles and inerts the content behind the scrim"
        );
    }
    // Escape closes the open drawer, and growing past the breakpoint does too.
    let keys = js_segment(r#"document.addEventListener("keydown""#, "function bind()");
    assert!(
        keys.contains("closeDrawers()"),
        "the Escape handler must close the open drawer"
    );
    let bind = js_segment("function bind()", "async function boot()");
    assert!(
        bind.contains(r#"window.addEventListener("resize""#) && bind.contains("closeDrawers()"),
        "bind must close stale drawers when the window grows past the drawer breakpoint"
    );
}

#[test]
fn coarse_pointers_get_44px_targets_and_no_keyboard_hints() {
    // The touch-target block is the last coarse-pointer block in the file;
    // slice from its start so dense primitive sizes earlier in the file
    // cannot satisfy these assertions by accident.
    let start = APP_CSS
        .rfind("@media (pointer: coarse)")
        .expect("web/app.css must define coarse-pointer rules");
    let coarse = &APP_CSS[start..];
    for fragment in [
        ".icon-btn",
        ".icon-btn-sm",
        ".mini-btn",
        ".btn",
        ".channel-item",
        ".bot-list-item",
        ".sidebar-link",
        ".tab",
        ".mention-btn",
        ".member-chip",
        ".send-btn",
        ".composer textarea",
        ".switch",
    ] {
        assert!(
            coarse.contains(fragment),
            "the coarse-pointer block must size the {fragment} touch target"
        );
    }
    assert!(
        coarse.matches("44px").count() >= 6,
        "coarse-pointer targets must be at least 44px, found {} 44px declarations",
        coarse.matches("44px").count()
    );
    assert!(
        APP_CSS.contains("[data-shortcut-hint]"),
        "web/app.css must hide keyboard-only hints on coarse pointers"
    );
}

#[test]
fn safe_area_insets_guard_composer_drawers_and_toasts() {
    for fragment in [
        "--safe-bottom: env(safe-area-inset-bottom, 0px)",
        "--safe-left: env(safe-area-inset-left, 0px)",
        "--safe-right: env(safe-area-inset-right, 0px)",
    ] {
        assert!(
            APP_CSS.contains(fragment),
            "web/app.css must define the {fragment} safe-area token"
        );
    }
    let composer = css_rule_block(APP_CSS, ".composer-wrap {");
    assert!(
        composer.contains("calc(var(--space-4) + var(--safe-bottom))"),
        ".composer-wrap must pad above the home indicator so the composer clears it"
    );
    assert!(
        APP_CSS.contains("padding-bottom: calc(12px + var(--safe-bottom))"),
        "the phone composer padding must keep the safe-area inset over its shorthand padding"
    );
    let sidebar = css_rule_block(APP_CSS, ".sidebar {");
    assert!(
        sidebar.contains("var(--safe-bottom)"),
        ".sidebar must pad its foot above the home indicator"
    );
    assert!(
        APP_CSS.contains("padding-left: calc(var(--space-3) + var(--safe-left))"),
        "the sidebar drawer must clear a landscape notch"
    );
    assert!(
        APP_CSS.contains("padding-right: var(--safe-right)"),
        "the ops drawer must clear a landscape notch"
    );
}

#[test]
fn modal_focus_trap_moves_focus_in_and_returns_it_on_close() {
    // One helper path serves every modal opened via openModal: the opener
    // is remembered only when no modal is open, closeModal hands focus
    // back to it, and initialModalFocus prefers the first form field.
    let modal = js_segment("function openModal(modal)", "function modalCloseButton()");
    for fragment in [
        "app.modalReturnFocus = document.activeElement",
        "returnFocus.focus({ preventScroll: true })",
        "function initialModalFocus(dialog)",
        "input:not([disabled]), textarea:not([disabled]), select:not([disabled])",
        "restoreFocusDescriptor(root, previousFocus)",
    ] {
        assert!(
            modal.contains(fragment),
            "the modal focus helpers must include {fragment} so opening moves focus inside the dialog and closing returns it to the opener"
        );
    }
    let dialog = js_segment(
        "function dialogAttrs(extraClass",
        "function loadingState(text)",
    );
    for fragment in [
        r#"role="dialog""#,
        r#"aria-modal="true""#,
        r#"aria-labelledby="modalTitle""#,
    ] {
        assert!(
            dialog.contains(fragment),
            "dialogAttrs must render {fragment} so every modal is an announced dialog"
        );
    }
    // Escape closes the modal and Tab/Shift+Tab cycle inside it.
    let keys = js_segment(r#"document.addEventListener("keydown""#, "function bind()");
    for fragment in [
        "if (app.modal)",
        "closeModal();",
        r#"event.key === "Tab""#,
        "focusableIn(dialog)",
        "first.focus({ preventScroll: true })",
        "last.focus({ preventScroll: true })",
    ] {
        assert!(
            keys.contains(fragment),
            "the document keydown handler must include {fragment} so Escape closes the modal and Tab traps focus inside it"
        );
    }
}

#[test]
fn ops_and_bot_tabs_use_roving_tabindex_with_arrow_keys() {
    // Ops rail: roving tabindex plus aria-selected, arrow/Home/End moves.
    let ops = js_segment("function renderOps()", "function setOpsTab");
    for fragment in [
        r#"button.setAttribute("aria-selected", String(active))"#,
        "button.tabIndex = active ? 0 : -1",
        "restoreFocusDescriptor(opsEl, focus)",
    ] {
        assert!(
            ops.contains(fragment),
            "renderOps must include {fragment} so the active ops tab is selected and tabbable while focus survives repaints"
        );
    }
    let ops_keys = js_segment(
        r##"const opsTabs = $("#opsTabs");"##,
        "// Bot modal tabs follow",
    );
    for fragment in [
        r#"event.key === "ArrowRight""#,
        r#"event.key === "ArrowLeft""#,
        r#"event.key === "Home""#,
        r#"event.key === "End""#,
        "setOpsTab(next, true)",
    ] {
        assert!(
            ops_keys.contains(fragment),
            "the ops tab keydown handler must include {fragment} so Left/Right/Home/End move between tabs with focus"
        );
    }
    for fragment in [
        r#"role="tablist""#,
        r#"id="ops-tab-review""#,
        r#"aria-controls="opsBody""#,
    ] {
        assert!(
            INDEX_HTML.contains(fragment),
            "web/index.html ops tabs must include {fragment} for the tablist pattern"
        );
    }

    // Bot modal tabs use the same pattern inside the dialog.
    let bot = js_segment("function botModal()", "function botProfile(bot)");
    for fragment in [
        r#"id="bot-tab-${tab}""#,
        r#"aria-controls="bot-tabpanel""#,
        r#"tabindex="${modal.tab === tab ? 0 : -1}""#,
        r#"role="tabpanel""#,
        r#"aria-labelledby="bot-tab-${"#,
    ] {
        assert!(
            bot.contains(fragment),
            "botModal tabs must include {fragment} so they follow the WAI-ARIA tabs pattern"
        );
    }
    let bot_keys = js_segment(
        "// Bot modal tabs follow",
        r#"window.addEventListener("resize""#,
    );
    for fragment in [
        ".modal-tabs [data-action='bot-tab']",
        r#"event.key === "ArrowRight""#,
        r#"event.key === "ArrowLeft""#,
        "#bot-tab-${next}",
    ] {
        assert!(
            bot_keys.contains(fragment),
            "the delegated bot-tab keydown handler must include {fragment} so arrow keys switch bot sections and move focus"
        );
    }
}

#[test]
fn mention_autocomplete_and_list_rows_are_keyboard_operable() {
    // Mention popup: arrows move the active row, Enter selects, Escape
    // dismisses, and the input announces the active row.
    let keys = js_segment(r#"input.addEventListener("keydown""#, "const opsTabs");
    for fragment in [
        r#"event.key === "ArrowDown""#,
        r#"event.key === "ArrowUp""#,
        "selectMention(app.mention.index)",
        "closeMentionPopover()",
    ] {
        assert!(
            keys.contains(fragment),
            "the composer keydown handler must include {fragment} so the mention popup is fully keyboard operable"
        );
    }
    let popover = js_segment("function renderMentionPopover()", "function selectMention");
    for fragment in [
        r#"input.setAttribute("aria-activedescendant", activeId)"#,
        r#"aria-selected="${active}""#,
        r#"tabindex="-1""#,
    ] {
        assert!(
            popover.contains(fragment),
            "renderMentionPopover must include {fragment} so the active suggestion is announced without entering the tab order"
        );
    }

    // Channel and teammate rows are native buttons (Enter/Space activate
    // them for free) and every rebuilt list restores focus after a repaint.
    let sidebar = js_segment("function renderSidebar()", "function renderSidebarFooter()");
    for fragment in [
        r#"<button class="channel-item"#,
        r#"data-action="select-channel""#,
        r#"<button class="bot-list-item"#,
        "restoreFocusDescriptor(sidebar, focus)",
    ] {
        assert!(
            sidebar.contains(fragment),
            "renderSidebar must include {fragment} so rows stay keyboard operable and keep focus across re-renders"
        );
    }
    for fragment in [
        "restoreFocusDescriptor(opsEl, focus)",
        "restoreFocusDescriptor(memberRow, memberFocus)",
        "restoreFocusDescriptor(actions, actionsFocus)",
        "restoreFocusDescriptor(bar, mentionFocus)",
    ] {
        assert!(
            APP_JS.contains(fragment),
            "web/app.js must include {fragment} so focus survives ops, header, team-action and mention-bar repaints"
        );
    }
    // The shared descriptor also captures element ids and handles, so
    // form fields and mention buttons restore to the same control, and a
    // vanished row falls back to a same-action neighbour.
    let helpers = js_segment(
        "function focusDescriptor(container)",
        "// ---------- api ----------",
    );
    for fragment in [
        "elementId: active.id",
        "handle: active.dataset.handle",
        "document.getElementById(descriptor.elementId)",
        "neighbour",
    ] {
        assert!(
            helpers.contains(fragment),
            "the focus helpers must include {fragment} so re-renders restore focus to the same control or a sensible neighbour"
        );
    }
}

#[test]
fn index_html_landmarks_live_regions_and_button_names() {
    for fragment in [
        r##"<aside class="sidebar" id="sidebar" aria-label="Workspace">"##,
        r##"<nav class="channel-nav" id="channelNav" aria-label="Channels">"##,
        r##"<section class="sidebar-section" aria-label="Teammates">"##,
        r##"<main class="main" id="main">"##,
        r##"<aside class="ops" id="ops" aria-label="Operations">"##,
        r##"<form class="composer" id="composer">"##,
        r##"<label class="sr-only" for="composerInput">Message the channel</label>"##,
        r##"id="mentionBar" role="group" aria-label="Mention a teammate""##,
        r##"class="brand-mark" role="img" aria-label="Bricks""##,
        r##"<img src="/assets/bricks-mark.svg" alt="">"##,
        r##"<a class="skip-link" href="#messageList">Skip to conversation</a>"##,
        r##"id="messageList" role="log" aria-live="polite" aria-label="Conversation" tabindex="-1""##,
        r##"id="typingBar" role="status""##,
        r##"id="toastRoot" aria-live="polite""##,
    ] {
        assert!(
            INDEX_HTML.contains(fragment),
            "web/index.html must include {fragment} so the workspace landmarks, composer label and live regions are announced"
        );
    }
    // The channel and teammate containers hold buttons, not listitems, so a
    // list role on them would misreport the contents; the labelled nav and
    // section landmarks carry the grouping instead.
    assert!(
        !INDEX_HTML.contains(r##"role="list""##),
        "web/index.html must not put role=list on containers whose children are buttons"
    );

    // Every static button names itself with visible text or an accessible
    // name, so icon-only controls are never announced as bare buttons.
    let mut rest = INDEX_HTML;
    let mut buttons = 0;
    while let Some(start) = rest.find("<button") {
        let after = &rest[start..];
        let Some(open_end) = after.find('>') else {
            panic!("web/index.html button opening tag must close");
        };
        let open_tag = &after[..open_end];
        let Some(close) = after.find("</button>") else {
            panic!("web/index.html button {open_tag} must close");
        };
        let inner = &after[open_end + 1..close];
        let mut text = String::new();
        let mut in_tag = false;
        for ch in inner.chars() {
            match ch {
                '<' => in_tag = true,
                '>' => in_tag = false,
                _ if !in_tag => text.push(ch),
                _ => {}
            }
        }
        assert!(
            open_tag.contains("aria-label")
                || open_tag.contains("aria-labelledby")
                || !text.trim().is_empty(),
            "every static <button> must have visible text or an accessible name, found {open_tag}"
        );
        buttons += 1;
        rest = &after[close + "</button>".len()..];
    }
    assert!(
        buttons >= 10,
        "the static button audit must cover the whole shell, found only {buttons} buttons"
    );
}

#[test]
fn app_js_hides_decorative_marks_and_announces_states_once() {
    // Avatars are emoji or initials beside a visible name: decorative, so
    // they stay out of the accessibility tree everywhere they render.
    let avatars = js_segment("function botAvatar(bot, size", "function currentTeam()");
    assert!(
        avatars.contains(r##"class="avatar ${size}" aria-hidden="true""##),
        "botAvatar and userAvatar must render aria-hidden decorative avatars"
    );
    assert_eq!(
        APP_JS.matches("mini-avatar").count(),
        APP_JS
            .matches(r##"class="mini-avatar" aria-hidden="true""##)
            .count(),
        "every mini-avatar span must be aria-hidden so emoji avatars do not pollute button names"
    );
    assert!(
        ICONS_JS.contains(r##"aria-hidden="true" focusable="false""##),
        "web/icons.js must keep decorative SVG icons out of the tab order and accessibility tree"
    );

    // Counts and presence the eye reads from badges and dots are announced
    // as sr-only text; generic elements ignore aria-label, so the badge
    // cannot carry its meaning that way.
    let sidebar = js_segment("function renderSidebar()", "function renderSidebarFooter()");
    for fragment in [
        r##"class="channel-badge" aria-hidden="true""##,
        r##"class="sr-only">${count} bot"##,
        "in channel",
        r##"class="online-dot ${bot.enabled ? "" : "off"}" aria-hidden="true""##,
        r##"class="sr-only">${bot.enabled ? "enabled" : "disabled"}</span>"##,
        r##"'aria-current="true"'"##,
    ] {
        assert!(
            sidebar.contains(fragment),
            "renderSidebar must include {fragment} so the active channel and bot presence are announced as text"
        );
    }
    assert!(
        !sidebar.contains(r##"channel-badge" aria-label"##),
        "renderSidebar must not put aria-label on the generic channel badge span, where it is ignored"
    );
    assert!(
        !APP_JS.contains(r##"role="separator""##),
        "web/app.js must not mark the dated day divider as a separator, which would swallow its label"
    );

    // Every modal section is built through dialogAttrs, so role, aria-modal
    // and the labelledby title cannot be forgotten on a new modal.
    assert_eq!(
        APP_JS.matches("<section ${dialogAttrs").count(),
        8,
        "every modal renderer must open its dialog through dialogAttrs"
    );
    assert!(
        APP_JS.contains(r##"data-action="close-modal" aria-label="Close dialog""##),
        "the modal close icon button must carry an accessible name"
    );

    // Error toasts interrupt, ordinary toasts stay polite, under the
    // aria-live region declared in index.html.
    let toast = js_segment("function toast(message, kind", "function updateLive()");
    assert!(
        toast.contains(r##"kind === "error" ? "alert" : "status""##),
        "toast must use role=alert for errors and role=status otherwise"
    );

    // The typing indicator repaints only when its text changes, so a screen
    // reader hears each state once instead of on every refresh.
    let typing = js_segment("function renderTyping()", "function renderMentions()");
    for fragment in [
        "bar.dataset.state === text",
        "typing-dots\" aria-hidden=\"true\"",
    ] {
        assert!(
            typing.contains(fragment),
            "renderTyping must include {fragment} so the indicator is announced once per change"
        );
    }
    let bar = css_rule_block(APP_CSS, ".typing-bar {");
    assert!(
        bar.contains("color: var(--muted-2)") && bar.contains("font-size: var(--text-xs)"),
        ".typing-bar must stay visually subtle in the muted small-text tokens"
    );
}

/// The `#rrggbb` value of a `--name` token in web/app.css, as 0-255 channels.
fn token_rgb(name: &str) -> [f64; 3] {
    let marker = format!("{name}: #");
    let start = APP_CSS
        .find(&marker)
        .unwrap_or_else(|| panic!("web/app.css must define the {name} hex token"));
    let hex = &APP_CSS[start + marker.len()..start + marker.len() + 6];
    [0usize, 2, 4]
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("token hex must be valid") as f64)
}

/// The `rgba()` value of a `--name` token in web/app.css.
fn token_rgba(name: &str) -> ([f64; 3], f64) {
    let marker = format!("{name}: rgba(");
    let start = APP_CSS
        .find(&marker)
        .unwrap_or_else(|| panic!("web/app.css must define the {name} rgba token"));
    let rest = &APP_CSS[start + marker.len()..];
    let end = rest.find(')').expect("rgba token must close");
    let parts: Vec<&str> = rest[..end].split(',').collect();
    assert_eq!(parts.len(), 4, "{name} rgba token must have four channels");
    let channel = |index: usize| {
        parts[index]
            .trim()
            .parse::<f64>()
            .unwrap_or_else(|_| panic!("{name} rgba channel {index} must be numeric"))
    };
    ([channel(0), channel(1), channel(2)], channel(3))
}

fn relative_luminance(rgb: [f64; 3]) -> f64 {
    let linear = rgb.map(|channel| {
        let c = channel / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
}

fn contrast_ratio(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn assert_contrast(fg: &str, bg: &str, minimum: f64) {
    let ratio = contrast_ratio(token_rgb(fg), token_rgb(bg));
    assert!(
        ratio >= minimum,
        "{fg} on {bg} must be at least {minimum}:1, computed {ratio:.2}:1"
    );
}

/// Contrast of `fg` text on the translucent `dim` tint composited over `surface`.
fn assert_contrast_on_dim(fg: &str, dim: &str, surface: &str, minimum: f64) {
    let (dim_rgb, alpha) = token_rgba(dim);
    let surface_rgb = token_rgb(surface);
    let mut blended = [0.0f64; 3];
    for (i, channel) in blended.iter_mut().enumerate() {
        *channel = alpha * dim_rgb[i] + (1.0 - alpha) * surface_rgb[i];
    }
    let ratio = contrast_ratio(token_rgb(fg), blended);
    assert!(
        ratio >= minimum,
        "{fg} on {dim} over {surface} must be at least {minimum}:1, computed {ratio:.2}:1"
    );
}

#[test]
fn text_tokens_meet_wcag_contrast_on_their_surfaces() {
    // Primary text is AAA (7:1) on every surface it renders on.
    for surface in ["--bg", "--bg-soft", "--panel", "--panel-2"] {
        assert_contrast("--text", surface, 7.0);
    }
    // Cream is the strong-emphasis text color on the same dark surfaces.
    for surface in ["--bg", "--panel", "--panel-2"] {
        assert_contrast("--cream", surface, 7.0);
    }
    // Secondary text is AA (4.5:1) on the panels, and on the surfaces
    // behind hover and popover states (--bg-soft rails, --panel-3) too.
    for text in ["--muted", "--muted-2"] {
        for surface in ["--bg", "--bg-soft", "--panel", "--panel-2", "--panel-3"] {
            assert_contrast(text, surface, 4.5);
        }
    }
    // Status and accent colors carry text (pills, chips, decisions,
    // toasts, timeline icons), so they must clear 4.5:1 as text, not only
    // as fills.
    for text in [
        "--green",
        "--amber",
        "--red",
        "--blue",
        "--accent",
        "--accent-soft",
    ] {
        for surface in ["--bg", "--bg-soft", "--panel", "--panel-2", "--panel-3"] {
            assert_contrast(text, surface, 4.5);
        }
    }
    // The *-dim tokens are translucent tints of their status color over a
    // surface; status text on its own dim fill (status pills, run chips,
    // decision badges, error boxes) must still clear 4.5:1 on the surfaces
    // those elements actually sit on.
    for (text, dim) in [
        ("--green", "--green-dim"),
        ("--amber", "--amber-dim"),
        ("--red", "--red-dim"),
        ("--blue", "--blue-dim"),
        ("--accent", "--accent-dim"),
        ("--accent-soft", "--accent-dim"),
    ] {
        for surface in ["--bg", "--bg-soft", "--panel", "--panel-2"] {
            assert_contrast_on_dim(text, dim, surface, 4.5);
        }
    }
    // Accent fills carry the dark --on-accent text token, never cream:
    // cream on --accent computed to about 2.1:1. This covers the lighter
    // --accent-soft hover fill on primary buttons too.
    assert_contrast("--on-accent", "--accent", 4.5);
    assert_contrast("--on-accent", "--accent-soft", 4.5);
    let primary = css_rule_block(APP_CSS, ".btn-accent {");
    assert!(
        primary.contains("background: var(--accent)")
            && primary.contains("color: var(--on-accent)"),
        ".btn-primary must put --on-accent text on the --accent fill"
    );
    assert!(
        css_rule_block(APP_CSS, ".brand-mark {").contains("color: var(--on-accent)"),
        ".brand-mark must put --on-accent text on its --accent fill"
    );
    assert!(
        css_rule_block(APP_CSS, ".tab-count {").contains("color: var(--on-accent)"),
        ".tab-count must put --on-accent text on its --accent fill"
    );
}

#[test]
fn reduced_motion_block_and_focus_ring_are_enforced() {
    // Reduced motion: transitions and animations become near-instant and
    // smooth scrolling turns off, while end states still apply (the
    // block lands after every component rule, so it wins).
    let start = APP_CSS
        .find("@media (prefers-reduced-motion: reduce)")
        .expect("web/app.css must define a prefers-reduced-motion block");
    let reduced = &APP_CSS[start..];
    for fragment in [
        "animation-duration: 0.01ms !important",
        "animation-iteration-count: 1 !important",
        "transition-duration: 0.01ms !important",
        "scroll-behavior: auto !important",
    ] {
        assert!(
            reduced.contains(fragment),
            "the reduced-motion block must include {fragment} so state changes stay visible without travel"
        );
    }

    // The focus ring is a solid accent ring offset by a --bg gap. At the
    // old 12% alpha tint it blended to roughly 1.2:1 against --panel and
    // was effectively invisible; a focus indicator needs 3:1 non-text
    // contrast against the surfaces it sits on.
    assert!(
        APP_CSS.contains("--focus-ring: 0 0 0 2px var(--bg), 0 0 0 5px var(--accent)"),
        "--focus-ring must be a solid --accent ring offset by a --bg gap"
    );
    for surface in ["--bg", "--panel", "--panel-2", "--panel-3"] {
        let ratio = contrast_ratio(token_rgb("--accent"), token_rgb(surface));
        assert!(
            ratio >= 3.0,
            "--accent focus ring on {surface} must clear 3:1, computed {ratio:.2}:1"
        );
    }
    // Elements without their own :focus-visible rule fall back to the
    // global solid outline with an offset.
    let global = css_rule_block(APP_CSS, "*:focus-visible");
    assert!(
        global.contains("outline: 2px solid var(--accent)")
            && global.contains("outline-offset: 2px"),
        "*:focus-visible must give every other interactive element a solid accent outline with an offset"
    );
    assert!(
        APP_CSS.matches(":focus-visible").count() >= 12,
        "the component :focus-visible rules plus the global fallback must cover the interactive primitives"
    );

    // outline: none/0 may only remove the default outline when the same
    // stylesheet replaces it: either the same rule sets the --focus-ring
    // shadow (the component :focus-visible rules), or the rule is a base
    // input rule whose :focus companion sets the ring (the composer
    // textarea is ringed by .composer:focus-within).
    let companions: [(&str, &str); 3] = [
        (".composer textarea", ".composer:focus-within"),
        (".input, .select, .textarea", ".input:focus,"),
        (".field input, .field textarea", ".field input:focus,"),
    ];
    let mut audited = 0;
    let mut violations = Vec::new();
    for chunk in APP_CSS.split('}') {
        let Some(brace) = chunk.rfind('{') else {
            continue;
        };
        let declarations = &chunk[brace + 1..];
        if !declarations.contains("outline: none") && !declarations.contains("outline: 0") {
            continue;
        }
        audited += 1;
        if declarations.contains("box-shadow: var(--focus-ring)") {
            continue;
        }
        let selector_start = chunk[..brace].rfind('{').map(|i| i + 1).unwrap_or(0);
        let raw_selector = &chunk[selector_start..brace];
        // A comment heading the rule rides along in the same chunk; the
        // selector is whatever follows the last comment close.
        let raw_selector = raw_selector.rsplit("*/").next().unwrap_or(raw_selector);
        let selector = raw_selector
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let replaced = companions.iter().any(|(base, companion)| {
            selector.as_str() == *base
                && css_rule_block(APP_CSS, companion).contains("box-shadow: var(--focus-ring)")
        });
        if !replaced {
            violations.push(selector);
        }
    }
    assert!(
        violations.is_empty(),
        "outline removal must be replaced by the --focus-ring shadow in the same rule or a companion :focus rule, found: {violations:?}"
    );
    assert!(
        audited >= 12,
        "the outline audit must cover the component focus rules, found only {audited}"
    );
}

/// The quoted string at the first non-whitespace byte of `text`, with the
/// remainder after its closing quote. Returns None when the next token is
/// not a quoted string. Assumes no escaped quotes, which holds for the
/// icon names and empty-state arguments this guard scans.
fn leading_quoted(text: &str) -> Option<(&str, &str)> {
    let text = text.trim_start();
    let quote = text.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let after = &text[quote.len_utf8()..];
    let end = after.find(quote)?;
    Some((&after[..end], &after[end + quote.len_utf8()..]))
}

fn add_unique_name(names: &mut Vec<String>, name: &str) {
    let name = name.trim();
    if !name.is_empty() && !names.iter().any(|existing| existing == name) {
        names.push(name.to_string());
    }
}

/// Icon names a ternary expression produces: the quoted strings right
/// after each `?` or `:` (quoted conditions such as `=== "dir"` are not
/// icon names and are skipped).
fn ternary_branch_names(expression: &str, names: &mut Vec<String>) {
    let mut rest = expression;
    while let Some(position) = rest.find(['?', ':']) {
        let after = &rest[position + 1..];
        if let Some((name, _)) = leading_quoted(after) {
            add_unique_name(names, name);
        }
        rest = after;
    }
}

/// Every double-quoted string in `segment` (assumes no escaped quotes).
fn quoted_strings(segment: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut rest = segment;
    while let Some(start) = rest.find('"') {
        let Some((value, remainder)) = leading_quoted(&rest[start..]) else {
            break;
        };
        values.push(value.to_string());
        rest = remainder;
    }
    values
}

/// Phase 07 design-system guard: one consolidated pin for the shipped
/// design bar, so later edits cannot quietly reintroduce the warm palette
/// or decorative body gradients, drop the accessibility media rules,
/// reference an icon the inline set does not define, or revive the guided
/// demo. The Phase 06 contrast ratios for the final token values are
/// pinned separately by `text_tokens_meet_wcag_contrast_on_their_surfaces`.
#[test]
fn design_system_guard_keeps_neutral_palette_primitives_and_first_run() {
    // Neutral palette: the pre-redesign warm browns and orange accent must
    // not come back in any token or component rule.
    let css_lower = APP_CSS.to_ascii_lowercase();
    for literal in ["#0f0d0b", "#e2603f", "#f08a64", "#181411", "#241e19"] {
        assert!(
            !css_lower.contains(literal),
            "web/app.css must not contain the old warm palette literal {literal}"
        );
    }

    // No decorative gradients on the page background: the standalone body
    // rule (the one painting the background, after the html,body height
    // rule) stays flat. A linear gradient elsewhere (a fade) is fine.
    let mut rest = APP_CSS;
    let mut body_block = None;
    while let Some(start) = rest.find("body {") {
        let block = &rest[start..];
        let end = block
            .find('}')
            .expect("web/app.css body rule must close with a brace");
        let candidate = &block[..end];
        if candidate.contains("background:") {
            body_block = Some(candidate);
            break;
        }
        rest = &block[end..];
    }
    let body_block =
        body_block.expect("web/app.css must define a standalone body rule painting the background");
    for gradient in ["radial-gradient", "linear-gradient"] {
        assert!(
            !body_block.contains(gradient),
            "the standalone body rule must not paint a decorative {gradient} background"
        );
    }

    // Primitives support: keyboard focus, reduced motion and coarse
    // pointers all keep their stylesheet rules.
    for fragment in [
        ":focus-visible",
        "prefers-reduced-motion",
        "pointer: coarse",
    ] {
        assert!(
            APP_CSS.contains(fragment),
            "web/app.css must contain {fragment} rules so keyboard focus, reduced motion and coarse pointers stay supported"
        );
    }

    // Icons: window.bricksIcon is defined, and every icon name referenced
    // from index.html or app.js exists in the inline set. References come
    // from data-icon slots, quoted or ternary icon(...) first arguments,
    // the traceIcon and chipIcon dispatch tables, and emptyOps marks.
    assert!(
        ICONS_JS.contains("window.bricksIcon"),
        "web/icons.js must define window.bricksIcon"
    );
    let mut referenced: Vec<String> = Vec::new();

    let mut rest = INDEX_HTML;
    while let Some(start) = rest.find("data-icon=") {
        let after = &rest[start + "data-icon=".len()..];
        match leading_quoted(after) {
            Some((name, remainder)) => {
                add_unique_name(&mut referenced, name);
                rest = remainder;
            }
            None => rest = after,
        }
    }

    let mut rest = APP_JS;
    while let Some(start) = rest.find("icon(") {
        let after = &rest[start + "icon(".len()..];
        let end = after.find([',', ')']).unwrap_or(after.len());
        let first_argument = &after[..end];
        if let Some((name, _)) = leading_quoted(first_argument) {
            add_unique_name(&mut referenced, name);
        } else {
            ternary_branch_names(first_argument, &mut referenced);
        }
        rest = after;
    }

    let trace_icon = js_segment("function traceIcon(kind)", "// ---------- focus helpers");
    for name in quoted_strings(trace_icon) {
        add_unique_name(&mut referenced, &name);
    }

    let chip_start = APP_JS
        .find("const chipIcon")
        .expect("web/app.js must define the run-chip icon selection");
    let chip_definition = &APP_JS[chip_start..];
    let chip_definition = &chip_definition[..chip_definition
        .find(';')
        .expect("the chipIcon definition must end with a semicolon")];
    ternary_branch_names(chip_definition, &mut referenced);

    // emptyOps(title, text, iconName): the optional third argument names
    // the empty-state mark handed to icon(iconName).
    let mut rest = APP_JS;
    while let Some(start) = rest.find("emptyOps(") {
        let mut after = &rest[start + "emptyOps(".len()..];
        let mut parsed = true;
        for _ in 0..2 {
            match leading_quoted(after) {
                Some((_, remainder)) => {
                    after = remainder.trim_start();
                    match after.strip_prefix(',') {
                        Some(stripped) => after = stripped,
                        None => {
                            parsed = false;
                            break;
                        }
                    }
                }
                None => {
                    parsed = false;
                    break;
                }
            }
        }
        if parsed {
            if let Some((name, _)) = leading_quoted(after) {
                add_unique_name(&mut referenced, name);
            }
        }
        rest = &rest[start + "emptyOps(".len()..];
    }

    // The names web/icons.js actually defines, parsed from its paths
    // lookup (quoted keys are hyphenated names).
    let paths = ICONS_JS
        .split("const paths = {")
        .nth(1)
        .expect("web/icons.js must define its paths lookup");
    let paths = paths
        .split("};")
        .next()
        .expect("web/icons.js paths lookup must close");
    let mut defined: Vec<String> = Vec::new();
    for line in paths.lines() {
        let line = line.trim_start();
        if line.is_empty() {
            continue;
        }
        if let Some(quoted) = line.strip_prefix('"') {
            if let Some((name, _)) = quoted.split_once('"') {
                add_unique_name(&mut defined, name);
            }
        } else if let Some((key, _)) = line.split_once(':') {
            add_unique_name(&mut defined, key);
        }
    }
    assert!(
        defined.len() >= 20,
        "the defined-icon scan must cover the inline icon set, found only {}",
        defined.len()
    );
    assert!(
        referenced.len() >= 20,
        "the icon reference scan must cover the icons used across web/index.html and web/app.js, found only {}: {referenced:?}",
        referenced.len()
    );
    for name in &referenced {
        assert!(
            defined.contains(name),
            "icon {name:?} is referenced from web/index.html or web/app.js but is not defined in web/icons.js"
        );
    }

    // First-run: no guided demo anywhere in the shell. The seeded
    // workspace replaced it, so neither file may reference a demo again.
    assert!(
        !APP_JS.to_ascii_lowercase().contains("demo"),
        "web/app.js must not reference the guided demo"
    );
    assert!(
        !INDEX_HTML.to_ascii_lowercase().contains("demo"),
        "web/index.html must not reference the guided demo"
    );
}

#[test]
fn accessibility_assets_keep_landmarks_tabs_dialog_and_motion_rules() {
    // Consolidated regression guard for the Phase 06 asset contract: the
    // earlier per-feature tests cover each behaviour in depth, and this
    // test pins the four asset-level facts together so a shell refactor
    // cannot drop one without failing here. Landmarks first: the sidebar,
    // main column and ops rail keep their labelled elements in document
    // order, and the composer form (with its label) lives inside main.
    for fragment in [
        r##"<aside class="sidebar" id="sidebar" aria-label="Workspace">"##,
        r##"<main class="main" id="main">"##,
        r##"<aside class="ops" id="ops" aria-label="Operations">"##,
        r##"<form class="composer" id="composer">"##,
        r##"<label class="sr-only" for="composerInput">Message the channel</label>"##,
        r##"<div id="modalRoot"></div>"##,
    ] {
        assert!(
            INDEX_HTML.contains(fragment),
            "web/index.html must include {fragment} so the landmarks and composer label survive shell refactors"
        );
    }
    let sidebar_pos = INDEX_HTML
        .find(r##"<aside class="sidebar""##)
        .expect("web/index.html must have the sidebar landmark");
    let main_pos = INDEX_HTML
        .find(r##"<main class="main""##)
        .expect("web/index.html must have the main landmark");
    let ops_pos = INDEX_HTML
        .find(r##"<aside class="ops""##)
        .expect("web/index.html must have the ops landmark");
    assert!(
        sidebar_pos < main_pos && main_pos < ops_pos,
        "web/index.html landmarks must stay in sidebar, main, ops document order"
    );
    let main_end = INDEX_HTML[main_pos..]
        .find("</main>")
        .expect("web/index.html main landmark must close")
        + main_pos;
    let main_segment = &INDEX_HTML[main_pos..main_end];
    assert!(
        main_segment.contains(r##"<form class="composer" id="composer">"##),
        "the composer form must live inside the main landmark"
    );
    let form_pos = main_segment
        .find(r##"<form class="composer""##)
        .expect("the composer form must exist inside main");
    let form_end = main_segment[form_pos..]
        .find("</form>")
        .expect("the composer form must close")
        + form_pos;
    let form_segment = &main_segment[form_pos..form_end];
    assert!(
        form_segment.contains(r##"for="composerInput""##)
            && form_segment.contains(r##"id="composerInput""##),
        "the composer form must label its textarea before the input it names"
    );

    // Ops tabs: one tablist, three tabs controlling the single panel, with
    // exactly one selected tab holding the roving tabindex at 0.
    let tabs_pos = INDEX_HTML
        .find(r##"id="opsTabs""##)
        .expect("web/index.html must have the ops tabs container");
    let panel_pos = INDEX_HTML[tabs_pos..]
        .find(r##"id="opsBody""##)
        .expect("web/index.html must have the ops tabpanel")
        + tabs_pos;
    let tabs_segment = &INDEX_HTML[tabs_pos..panel_pos];
    assert!(
        tabs_segment.contains(r##"role="tablist""##),
        "the ops tabs container must carry role=tablist"
    );
    assert_eq!(
        tabs_segment.matches(r##"role="tab""##).count(),
        3,
        "the ops tablist must contain exactly the Review, Activity and Team tabs"
    );
    assert_eq!(
        tabs_segment.matches(r##"aria-controls="opsBody""##).count(),
        3,
        "every ops tab must control the opsBody panel"
    );
    assert_eq!(
        tabs_segment.matches(r##"aria-selected="true""##).count(),
        1,
        "exactly one ops tab must be selected"
    );
    assert_eq!(
        tabs_segment.matches(r##"tabindex="0""##).count(),
        1,
        "exactly one ops tab must be in the tab order (roving tabindex)"
    );
    assert_eq!(
        tabs_segment.matches(r##"tabindex="-1""##).count(),
        2,
        "the unselected ops tabs must sit at tabindex=-1"
    );
    assert!(
        INDEX_HTML.contains(
            r##"<div class="ops-body" id="opsBody" role="tabpanel" aria-labelledby="ops-tab-review" tabindex="0"></div>"##
        ),
        "web/index.html ops panel must be a tabpanel labelled by its active tab"
    );

    // Modals: generated markup goes through dialogAttrs, which stamps the
    // dialog role, modality and title reference on every modal, and the
    // shell renderer provides the element that reference points at.
    let dialog = js_segment(
        "function dialogAttrs(extraClass",
        "function loadingState(text)",
    );
    for fragment in [
        r##"role="dialog""##,
        r##"aria-modal="true""##,
        r##"aria-labelledby="modalTitle""##,
    ] {
        assert!(
            dialog.contains(fragment),
            "dialogAttrs must render {fragment} so generated modals are announced dialogs"
        );
    }
    assert!(
        APP_JS.matches("<section ${dialogAttrs").count() >= 8,
        "every modal renderer must open its section through dialogAttrs"
    );
    let shell = js_segment("function modalShell(title, body)", "async function openBot");
    assert!(
        shell.contains(r##"id="modalTitle""##),
        "modalShell must provide the modalTitle element dialogAttrs references"
    );

    // Motion and pointer preferences: both media rules must exist, the
    // reduced-motion block must neutralise travel, and coarse pointers
    // must get the 44px targets with keyboard hints hidden.
    assert!(
        APP_CSS.contains("@media (prefers-reduced-motion: reduce)"),
        "web/app.css must contain a prefers-reduced-motion block"
    );
    assert!(
        APP_CSS.contains("@media (pointer: coarse)"),
        "web/app.css must contain pointer: coarse rules"
    );
    let reduced_start = APP_CSS
        .find("@media (prefers-reduced-motion: reduce)")
        .expect("web/app.css must define a prefers-reduced-motion block");
    let reduced = &APP_CSS[reduced_start..];
    for fragment in [
        "animation-duration: 0.01ms !important",
        "transition-duration: 0.01ms !important",
    ] {
        assert!(
            reduced.contains(fragment),
            "the reduced-motion block must include {fragment}"
        );
    }
    let coarse_start = APP_CSS
        .rfind("@media (pointer: coarse)")
        .expect("web/app.css must define coarse-pointer rules");
    let coarse = &APP_CSS[coarse_start..];
    assert!(
        coarse.contains("44px"),
        "the coarse-pointer block must size touch targets at 44px"
    );
    assert!(
        APP_CSS.contains("[data-shortcut-hint] {\n    display: none;"),
        "web/app.css must hide keyboard-only hints on coarse pointers"
    );
}
