<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Decisions

Every non-obvious decision and assumption is recorded here with its date and
reason, as required by `AGENTS.md`. Newest entries are appended at the bottom.

## 2026-11-09 — Workspace layout and package names

Crates live flat under `crates/<name>` and binaries under `bins/<name>`, as the
spec requires. Package names are prefixed with `smutje-` (`crates/protocol` is
the package `smutje-protocol`) so that crates can be published on crates.io
later without colliding with generic names such as `protocol` or `config`. Paths
stay as specified.

## 2026-11-09 — Toolchain and edition

The workspace uses Rust edition 2024 and pins `rust-toolchain.toml` to 1.95.0
with `rustfmt`, `clippy`, `rust-src`, and the `wasm32-unknown-unknown` target.
Pinning makes the container build, CI, and developer machines identical; the
target is pre-installed so the wasm checks cannot be forgotten.

## 2026-11-09 — Protocol crate must stay WASM-safe

`crates/protocol` depends only on `serde`, `serde_json`, `uuid` (std + serde,
without `v4`) and `chrono` (std + serde, without `clock`). UUID generation and
`Utc::now()` are only enabled by native crates, so the protocol crate compiles
for `wasm32-unknown-unknown` without JavaScript glue.

## 2026-11-09 — Version negotiation semantics

`PROTOCOL_VERSION` is `1` and `MIN_SUPPORTED_PROTOCOL_VERSION` is `1`. A peer
below the minimum or above the server's version is classified `incompatible`; a
peer between the minimum and the current version is `outdated` but accepted; an
exact match is `compatible`. The server never guesses at a future client's
frames, and the client shows an update screen on `incompatible`.

## 2026-11-09 — Session events: global id, subscribe-before-replay

`event_log.id` is a `bigserial` primary key, so ids are monotonic across all
sessions and a session's replay stream is a contiguous subsequence. On connect
the server subscribes to the broadcast hub *before* reading the database, then
replays from `after`, and drops live events with `id <= last_sent`. This avoids
both gaps and duplicates at the replay/live boundary, including when a client
lags and the server has to replay again.

## 2026-11-09 — Phase 1 development authentication

Until Phase 5 lands, one static token (`SMUTJE_DEV_TOKEN`, default `dev-token`)
protects all `/api/v1` routes. It is accepted as an `Authorization: Bearer`
header and, for the WebSocket only, as a `token` query parameter, because
browsers cannot set headers on a WebSocket handshake. All requests map to a
single fixed development user (`00000000-0000-0000-0000-000000000001`), which
keeps data stable across container restarts. The comparison runs over all bytes
to avoid an obvious length/early-exit timing signal, but this is explicitly not
a production authentication scheme.

## 2026-11-09 — Server configuration

Settings are read from an optional TOML file (`SMUTJE_CONFIG`) and then from
environment variables, with environment variables winning. The file rejects
unknown keys so typos surface immediately. The default listen address is
`0.0.0.0:8080` because the container is expected to run behind Traefik or a
compose port mapping; the default database URL matches
`deploy/docker-compose.yml`.

## 2026-11-09 — Storage scope in Phase 1

`crates/storage` ships a Postgres implementation (`PgStore`) behind repository
traits (`UserRepository`, `ProjectRepository`, `SessionRepository`,
`MessageRepository`, `EventRepository`). SQL is written with runtime-checked
`sqlx::query` calls, so building and testing never need a live database or
`DATABASE_URL`, and the binary embeds its migrations with
`sqlx::migrate!`.

**Deviation:** the phase scope mentions “SQLite kept compatible”. Phase 1 only
implements Postgres. The schema avoids Postgres-only data types where possible,
but `uuid`, `timestamptz`, `jsonb`, and `bigserial` need translation, so SQLite
needs a second migration set and a separate sqlx pool type. That work is
deferred to Phase 5 (storage hardening) and tracked in `docs/progress.md`; the
trait boundary already keeps it contained.

## 2026-11-09 — Integration tests use testcontainers, with a graceful skip

Storage and server integration tests use `TEST_DATABASE_URL` when present and
otherwise start a throwaway `postgres` container through testcontainers. If
neither a URL nor a reachable Docker socket exists, the tests print a skip
message and pass rather than failing. CI always sets `TEST_DATABASE_URL` with a
service container, so the skip path is never what CI relies on. Locally on
macOS with Rancher Desktop set `DOCKER_HOST=unix://$HOME/.rd/docker.sock`.

## 2026-11-09 — Client binary is a stub until Phase 6

`bins/client` contains only an empty `main`, but it is built for
`wasm32-unknown-unknown` in CI from Phase 1 onward. Adding the eframe dependency
and the real UI happens in Phase 6; keeping the target in the matrix from day
one catches accidental native-only additions early.

## 2026-11-09 — License policy

The project is AGPL-3.0-or-later. `deny.toml` allows AGPL, GPL-3.0, LGPL-3.0,
MPL-2.0, Apache-2.0, MIT, BSD, ISC, Unicode, Zlib, CC0, Unlicense, and OpenSSL
licences, which covers the planned dependency tree while excluding
incompatible licences. `cargo-deny` runs in CI with `unknown-registry` and
`unknown-git` denied. Because the server is network-facing, the web client and
deployment docs must expose the source link required by AGPL section 13; the
`deploy/README.md` documents this and the web UI link is added in Phase 6.

## 2026-11-09 — MSRV 1.95 and cargo-deny exceptions

The workspace declares `rust-version = "1.95"` to match the pinned toolchain.
This was raised from 1.85 because `cargo-deny` flagged `time < 0.3.47`
(RUSTSEC-2026-0009, stack exhaustion on RFC 2822 parsing) and the patched
release declares a newer MSRV; the MSRV-aware resolver refused to upgrade while
the workspace claimed 1.85. The toolchain was already pinned to 1.95.0, so
nothing about the supported compiler actually changed.

`cargo-deny` now passes all four checks. Two dependency decisions support that:

- `testcontainers` was upgraded from 0.23 to 0.27 (with
  `testcontainers-modules` 0.15) because 0.23 pulled `tokio-tar`, which has
  RUSTSEC-2025-0111 (PAX header smuggling, CVE-2025-62518) and no safe upgrade.
  The 0.27 line uses `astral-tokio-tar` and `bollard` 0.20 (which also drops the
  unmaintained `rustls-pemfile`). Test code is the only consumer.
- `astral-tokio-tar` carries an unmaintained advisory, RUSTSEC-2026-0440. It is
  ignored in `deny.toml` with a reason: it is a dev-only transitive dependency
  of `testcontainers`, never part of the server image, and only reads images
  the test harness itself starts. The ignore is revisited when `testcontainers`
  changes tar implementation again.
- `CDLA-Permissive-2.0` was added to the license allow list for
  `webpki-roots`; it is a permissive data license and AGPL-compatible.
