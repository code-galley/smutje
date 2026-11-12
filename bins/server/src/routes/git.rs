// SPDX-License-Identifier: AGPL-3.0-or-later
//! Git smart HTTP for a project's authoritative repository (spec Phase 9).
//!
//! Phase 4 put each project's remote in a bare repository on the server's
//! filesystem, which only an executor on the same machine can reach. These
//! three endpoints expose that repository over the same authenticated HTTP API
//! as everything else, so an executor anywhere can clone, fetch, and push.
//!
//! The protocol is implemented by handing the work to `git upload-pack` and
//! `git receive-pack` in stateless-RPC mode rather than by parsing pack
//! streams here: they are the reference implementation, and the surface we own
//! stays small enough to audit.
//!
//! Authentication is the ordinary bearer token, plus HTTP Basic so that Git
//! clients — which have no way to send a bearer token — can authenticate with
//! the access token as the password (see `auth.rs`).

use std::process::Stdio;

use axum::{
    Extension,
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use smutje_protocol::ProjectId;
use tokio::io::AsyncWriteExt as _;

use crate::{
    auth_service::AuthContext, error::ApiError, routes::projects::load_owned_project,
    state::AppState,
};

/// Services a client may ask for.
///
/// Anything else is refused rather than passed to `git`, so the endpoint can
/// never be talked into running an arbitrary subcommand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Service {
    /// Fetch and clone.
    UploadPack,
    /// Push.
    ReceivePack,
}

impl Service {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "git-upload-pack" => Some(Self::UploadPack),
            "git-receive-pack" => Some(Self::ReceivePack),
            _ => None,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::UploadPack => "git-upload-pack",
            Self::ReceivePack => "git-receive-pack",
        }
    }

    /// The `git` subcommand, without the `git-` prefix.
    const fn subcommand(self) -> &'static str {
        match self {
            Self::UploadPack => "upload-pack",
            Self::ReceivePack => "receive-pack",
        }
    }
}

/// Query string of `GET .../git/info/refs`.
#[derive(Debug, Deserialize)]
pub struct InfoRefsQuery {
    /// The service the client wants; the dumb protocol omits it.
    #[serde(default)]
    service: Option<String>,
}

/// `GET /api/v1/projects/{project_id}/git/info/refs`
///
/// The reference advertisement that opens every smart-HTTP conversation.
pub async fn info_refs(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
    Query(query): Query<InfoRefsQuery>,
) -> Result<Response, ApiError> {
    let repo = repository(&state, &context, project_id).await?;
    let service = query
        .service
        .as_deref()
        .and_then(Service::parse)
        .ok_or_else(|| {
            // The dumb protocol would need the repository to be laid out for
            // plain file serving; refusing is clearer than half-supporting it.
            ApiError::BadRequest(
                "only the smart Git protocol is supported; use a recent Git or jj".to_owned(),
            )
        })?;

    let output = tokio::process::Command::new(&state.settings.git_binary)
        .arg(service.subcommand())
        .arg("--stateless-rpc")
        .arg("--advertise-refs")
        .arg(&repo)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|error| ApiError::internal(anyhow::anyhow!("running git: {error}")))?;
    if !output.status.success() {
        return Err(ApiError::internal(anyhow::anyhow!(
            "git {} failed: {}",
            service.subcommand(),
            String::from_utf8_lossy(&output.stderr)
        )));
    }

    // The advertisement is prefixed with the service name in pkt-line format
    // and a flush packet; `--advertise-refs` does not emit that header.
    let mut body = packet_line(&format!("# service={}\n", service.name()));
    body.extend_from_slice(b"0000");
    body.extend_from_slice(&output.stdout);

    Ok(git_response(
        &format!("application/x-{}-advertisement", service.name()),
        Body::from(body),
    ))
}

/// `POST /api/v1/projects/{project_id}/git/git-upload-pack`
pub async fn upload_pack(
    state: State<AppState>,
    context: Extension<AuthContext>,
    path: Path<ProjectId>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    rpc(state, context, path, headers, body, Service::UploadPack).await
}

/// `POST /api/v1/projects/{project_id}/git/git-receive-pack`
pub async fn receive_pack(
    state: State<AppState>,
    context: Extension<AuthContext>,
    path: Path<ProjectId>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    rpc(state, context, path, headers, body, Service::ReceivePack).await
}

/// Runs one stateless-RPC exchange.
async fn rpc(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
    headers: HeaderMap,
    body: Bytes,
    service: Service,
) -> Result<Response, ApiError> {
    let repo = repository(&state, &context, project_id).await?;
    let body = decode_body(&headers, body)?;

    let mut child = tokio::process::Command::new(&state.settings.git_binary)
        .arg(service.subcommand())
        .arg("--stateless-rpc")
        .arg(&repo)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| ApiError::internal(anyhow::anyhow!("spawning git: {error}")))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(&body)
            .await
            .map_err(|error| ApiError::internal(anyhow::anyhow!("writing to git: {error}")))?;
        stdin
            .shutdown()
            .await
            .map_err(|error| ApiError::internal(anyhow::anyhow!("closing git stdin: {error}")))?;
    }

    let output = child
        .wait_with_output()
        .await
        .map_err(|error| ApiError::internal(anyhow::anyhow!("waiting for git: {error}")))?;
    if !output.status.success() {
        return Err(ApiError::internal(anyhow::anyhow!(
            "git {} failed: {}",
            service.subcommand(),
            String::from_utf8_lossy(&output.stderr)
        )));
    }

    Ok(git_response(
        &format!("application/x-{}-result", service.name()),
        Body::from(output.stdout),
    ))
}

/// Resolves the bare repository, checking that the caller owns the project.
async fn repository(
    state: &AppState,
    context: &AuthContext,
    project_id: ProjectId,
) -> Result<std::path::PathBuf, ApiError> {
    load_owned_project(state, project_id, context.user.id).await?;
    let sync = state
        .sync
        .as_ref()
        .ok_or_else(|| ApiError::Unavailable("project sync is disabled".to_owned()))?;
    let repo = sync.remote_path(project_id);
    if !repo.is_dir() {
        return Err(ApiError::NotFound("project repository"));
    }
    Ok(repo)
}

/// Git compresses request bodies when it judges them worth compressing.
fn decode_body(headers: &HeaderMap, body: Bytes) -> Result<Vec<u8>, ApiError> {
    let gzipped = headers
        .get(header::CONTENT_ENCODING)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.eq_ignore_ascii_case("gzip"));
    if !gzipped {
        return Ok(body.to_vec());
    }
    use std::io::Read as _;
    let mut decoder = flate2::read::GzDecoder::new(body.as_ref());
    let mut decoded = Vec::new();
    decoder
        .read_to_end(&mut decoded)
        .map_err(|error| ApiError::BadRequest(format!("malformed gzip body: {error}")))?;
    Ok(decoded)
}

/// Wraps a Git payload with the headers the protocol requires.
///
/// The no-cache headers matter: a proxy that caches a reference advertisement
/// hands clients a stale view of the repository.
fn git_response(content_type: &str, body: Body) -> Response {
    let mut response = (StatusCode::OK, body).into_response();
    let headers = response.headers_mut();
    if let Ok(value) = HeaderValue::from_str(content_type) {
        headers.insert(header::CONTENT_TYPE, value);
    }
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, max-age=0, must-revalidate"),
    );
    headers.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    headers.insert(
        header::EXPIRES,
        HeaderValue::from_static("Fri, 01 Jan 1980 00:00:00 GMT"),
    );
    response
}

/// Encodes one pkt-line: a four-digit hex length covering the whole line.
fn packet_line(payload: &str) -> Vec<u8> {
    let length = payload.len() + 4;
    let mut line = format!("{length:04x}").into_bytes();
    line.extend_from_slice(payload.as_bytes());
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_real_services_are_accepted() {
        assert_eq!(Service::parse("git-upload-pack"), Some(Service::UploadPack));
        assert_eq!(
            Service::parse("git-receive-pack"),
            Some(Service::ReceivePack)
        );
        // Anything else must never reach a `git` argument list.
        for hostile in [
            "git-daemon",
            "upload-pack",
            "git-upload-pack --exec",
            "",
            "../../bin/sh",
        ] {
            assert_eq!(Service::parse(hostile), None, "{hostile} was accepted");
        }
    }

    #[test]
    fn packet_lines_carry_their_own_length() {
        // The length is four hex digits and counts itself, so the advertised
        // header is exactly what Git expects to read back.
        assert_eq!(
            packet_line("# service=git-upload-pack\n"),
            b"001e# service=git-upload-pack\n".to_vec()
        );
        assert_eq!(packet_line("a"), b"0005a".to_vec());
        assert_eq!(packet_line(""), b"0004".to_vec());
    }

    #[test]
    fn an_uncompressed_body_passes_through_untouched() {
        let headers = HeaderMap::new();
        let body = Bytes::from_static(b"0000");
        assert_eq!(decode_body(&headers, body).expect("decode"), b"0000");
    }

    #[test]
    fn a_gzipped_body_is_inflated() {
        use std::io::Write as _;
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(b"want 1234").expect("compress");
        let compressed = encoder.finish().expect("finish");

        let mut headers = HeaderMap::new();
        headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
        assert_eq!(
            decode_body(&headers, Bytes::from(compressed)).expect("decode"),
            b"want 1234"
        );
    }

    #[test]
    fn a_body_that_lies_about_being_gzip_is_a_bad_request() {
        let mut headers = HeaderMap::new();
        headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
        let error = decode_body(&headers, Bytes::from_static(b"not gzip at all"));
        assert!(matches!(error, Err(ApiError::BadRequest(_))));
    }
}
