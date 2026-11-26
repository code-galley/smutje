// SPDX-License-Identifier: AGPL-3.0-or-later
//! The web client bundle embedded into the server binary.
//!
//! `build.rs` fails the build when `bins/client/dist` is missing or older than
//! the client's sources, so [`Assets`] always contains a bundle that matches
//! the revision being compiled. `SMUTJE_WEB_DIR` still overrides this in
//! development; see [`crate::app::build_app`].

use axum::{
    body::Body,
    http::{HeaderValue, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use rust_embed::RustEmbed;

/// The `trunk build --release` output, embedded without compression.
///
/// The raw bundle is roughly 11 MB and that is acceptable: skipping the
/// compression feature avoids a decompression step on every request and keeps
/// the wasm bytes exactly as `trunk` produced them.
#[derive(RustEmbed)]
#[folder = "../../bins/client/dist/"]
struct Assets;

/// Serves the embedded client and renders the shell for application routes.
pub async fn serve(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };

    if let Some(response) = asset(path) {
        return response;
    }

    // A path without a file extension is an application route, not a missing
    // file, so render the shell and let the client router resolve it. A path
    // with an extension is a missing asset and must stay a 404: serving HTML
    // for `/missing-asset.js` would turn a broken reference into a syntax
    // error in the browser.
    if std::path::Path::new(path).extension().is_none()
        && let Some(response) = asset("index.html")
    {
        return response;
    }

    StatusCode::NOT_FOUND.into_response()
}

/// Builds a response for an embedded asset, if the path names one.
fn asset(path: &str) -> Option<Response> {
    let file = Assets::get(path)?;

    let extension = std::path::Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str());
    let cache_control = if path == "index.html" {
        // The shell names the bundle and the bundle is not content-hashed, so
        // every load must revalidate it.
        "no-cache"
    } else {
        // Trunk runs with `filehash = false`, so an asset name does not identify
        // a build. A short max-age keeps repeat loads cheap without pinning a
        // stale bundle for a year.
        "public, max-age=300"
    };

    let length = file.data.len();
    let mut response = Response::new(Body::from(file.data.into_owned()));
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(mime(extension)),
    );
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(length as u64));
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(cache_control),
    );
    Some(response)
}

/// Maps a file extension to its content type.
fn mime(extension: Option<&str>) -> &'static str {
    match extension {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}
