//! Embedded web pages and assets.
//!
//! In release builds the `web/` and `assets/` folders are compiled into the
//! binary, so the app ships as one `.exe`. In debug builds rust-embed reads
//! them from disk on each request, so editing a page only needs a browser
//! refresh.

use axum::extract::Path;
use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use rust_embed::{Embed, EmbeddedFile};

#[derive(Embed)]
#[folder = "$CARGO_MANIFEST_DIR/../../web/"]
#[exclude = "node_modules/*"]
#[exclude = "*.json"]
#[exclude = ".*"]
struct Web;

#[derive(Embed)]
#[folder = "$CARGO_MANIFEST_DIR/../../assets/"]
struct Assets;

fn respond(file: Option<EmbeddedFile>) -> Response {
    match file {
        Some(file) => {
            let mime = file.metadata.mimetype().to_owned();
            (
                [
                    (header::CONTENT_TYPE, mime),
                    // Local server; always serve the current version so a
                    // settings change or app update shows up on refresh.
                    (header::CACHE_CONTROL, "no-cache".to_owned()),
                    (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
                ],
                file.data,
            )
                .into_response()
        }
        None => (StatusCode::NOT_FOUND, "not found").into_response(),
    }
}

pub async fn overlay_page() -> Response {
    respond(Web::get("overlay/index.html"))
}

pub async fn settings_page() -> Response {
    respond(Web::get("settings/index.html"))
}

pub async fn web_file(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    respond(Web::get(path))
}

pub async fn asset_file(Path(path): Path<String>) -> Response {
    respond(Assets::get(&path))
}
