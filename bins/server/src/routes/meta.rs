// SPDX-License-Identifier: AGPL-3.0-or-later
//! Server metadata used for protocol negotiation and version banners.

use axum::Json;
use smutje_protocol::MetaResponse;

/// Returns the server version and protocol compatibility range.
pub async fn get() -> Json<MetaResponse> {
    Json(MetaResponse::current())
}
