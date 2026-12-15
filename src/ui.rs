use axum::{
    http::header,
    response::{Html, IntoResponse, Response},
};

const INDEX: &str = include_str!("../web/index.html");
const APP_CSS: &str = include_str!("../web/app.css");
const APP_JS: &str = include_str!("../web/app.js");
const ICONS_JS: &str = include_str!("../web/icons.js");
const INTER_FONT: &[u8] = include_bytes!("../web/assets/fonts/inter-variable.woff2");

pub async fn index() -> Html<&'static str> {
    Html(INDEX)
}

pub async fn css() -> Response {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], APP_CSS).into_response()
}

pub async fn js() -> Response {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        APP_JS,
    )
        .into_response()
}

pub async fn icons_js() -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        ICONS_JS,
    )
        .into_response()
}

pub async fn font() -> Response {
    (
        [
            (header::CONTENT_TYPE, "font/woff2"),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        INTER_FONT,
    )
        .into_response()
}
