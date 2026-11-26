<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Deploying Smutje

Smutje ships as a single OCI image that runs under Docker or rootless Podman.
This directory contains the container image definition, compose files, a
Traefik overlay, and a Quadlet unit for systemd hosts.

## Quick start (Docker Compose)

```sh
cp .env.example .env        # edit the token/database values
docker compose --env-file .env -f deploy/docker-compose.yml up -d --build
```

The server listens on <http://127.0.0.1:8080>:

- `GET /healthz` – liveness (no auth)
- `GET /readyz` – readiness, checks the database (no auth)
- `/api/v1/*` – REST API, requires `Authorization: Bearer $SMUTJE_DEV_TOKEN`
- `WS /api/v1/sessions/{id}/events/ws` – session event stream (bearer auth)

Postgres data and server data live in the named volumes `smutje-postgres-data`
and `smutje-data`; both survive `docker compose down` (but not `down -v`).

The `.env` values are interpolated by compose. `DATABASE_URL` must point at the
`postgres` service in the compose network. `SMUTJE_DEV_TOKEN` is the temporary
Phase 1 dev credential; it will be replaced by real auth in Phase 4.

## Port

One listener serves the API, the WebSocket and the web UI. `SMUTJE_PORT`
(default `8080`) is interpolated into the compose port mapping, the bind address
and the healthcheck, so changing it in `.env` is enough:

```sh
SMUTJE_PORT=9000 docker compose --env-file .env -f deploy/docker-compose.yml up -d
```

## Web UI

The web client is built with `trunk` during the image build and **embedded in the
server binary**: `docker compose build` needs network access the first time, because
trunk downloads `wasm-bindgen` and `wasm-opt`. There is no `dist/` mount and no
`SMUTJE_WEB_DIR` to set for a normal deployment.

A local server build embeds the bundle too, and fails if it is missing or older than
the client sources:

```sh
cd bins/client && trunk build --release   # after touching client code
cd ../.. && mbx build -p smutje-server
```

`SMUTJE_WEB_DIR` still overrides the embedded bundle at runtime, which is useful for
iterating with `trunk serve`.

## Podman (rootless)

The equivalent rootless file needs no privileged mode:

```sh
podman-compose --env-file .env -f deploy/podman-compose.yml up -d
```

For a systemd-managed single container, install the Quadlet unit:

```sh
mkdir -p ~/.config/containers/systemd ~/.config/smutje
cp deploy/quadlet/smutje.container ~/.config/containers/systemd/
cp .env.example ~/.config/smutje/smutje.env   # edit as needed
systemctl --user daemon-reload
systemctl --user enable --now smutje.service
```

Run Postgres separately or use the compose file; the unit reads `DATABASE_URL`
from `~/.config/smutje/smutje.env`.

## Traefik (TLS, HTTPS redirect, WebSockets)

```sh
cp .env.example .env        # set SMUTJE_DOMAIN and ACME_EMAIL
docker compose --env-file .env \
  -f deploy/docker-compose.yml \
  -f deploy/docker-compose.traefik.yml up -d --build
```

The overlay:

- exposes ports 80/443 and redirects HTTP to HTTPS,
- obtains certificates from Let's Encrypt via the TLS-ALPN-01 challenge
  (`SMUTJE_DOMAIN` must resolve to the host and port 443 must be reachable),
- adds HSTS and other security headers,
- routes the API, including the WebSocket event stream, to the server. Traefik
  proxies the `Upgrade` handshake for ordinary HTTP routers; no extra
  middleware is required.

The stack still publishes `8080` directly (from the base compose file). On a
public host, remove that port mapping (or firewall it) so all traffic goes
through Traefik.

For a static Traefik deployment without the overlay, use
`deploy/traefik/traefik.yml` plus the dynamic example in
`deploy/traefik/dynamic/smutje.yml`; adjust the host name and ACME email there.
Traefik does not expand environment variables in its static YAML, so the email
must be edited in the file or overridden with the corresponding CLI flag.

### Sandbox runtime socket (later phases)

The server reaches the host container runtime through a mounted socket for
sandboxed agent containers. Prefer the rootless Podman socket
(`$XDG_RUNTIME_DIR/podman/podman.sock`) over the Docker socket. Mounting the
Docker socket gives the container root-equivalent control of the host and is a
real security trade-off; only enable it on hosts you trust and keep the mount
read-only where possible. Phase 1 does not require the socket.

## Agent configuration

The server runs the agent loop when `SMUTJE_MODEL` names a model
(`provider/model`) and at least one provider is configured. Providers can be
configured with environment keys (`OPENAI_API_KEY`, `ANTHROPIC_API_KEY`,
`SMUTJE_OLLAMA_BASE_URL`, ...), by storing a key through
`PUT /api/v1/providers/{id}/credentials` (encrypted at rest), or in an
OpenCode-compatible `opencode.json`.

Set `SMUTJE_ENCRYPTION_KEY` to a stable base64 32-byte value in production; the
development fallback derives a key from `SMUTJE_DEV_TOKEN`. Bash runs in a
container only when `SMUTJE_SANDBOX_IMAGE` is set, so set it for any deployment
that exposes the agent to other users. Permission prompts reach controllers as
events; `SMUTJE_PERMISSION_TIMEOUT` controls auto-deny.

## MCP and language servers

MCP servers and LSP servers run inside the executor, which in the compose
deployment is the server container. Local MCP commands (for example `npx`) and
language-server binaries (`rust-analyzer`, `gopls`, ...) must therefore exist in
that image. The slim runtime image only ships `ca-certificates` and `curl`; add
the tools you need to `deploy/Containerfile`, or use remote MCP servers and no
LSP. Configuration lives in each project's `opencode.json` under `mcp` and
`lsp`, exactly as in OpenCode.

## Jujutsu sync

Set `SMUTJE_SYNC=1` to give each project an authoritative bare Git repository
under `<SMUTJE_DATA_DIR>/repos` and a jj working copy under
`<SMUTJE_DATA_DIR>/projects`. This requires `jj` (0.34.x) and `git` in the
server image; the slim runtime image does not include them, so the compose files
default `SMUTJE_SYNC=0`. Keep the data volume: it holds both the repos and the
working copies. Until real auth lands, `GET /projects/{id}/sync` exposes host
paths for the development CLI; do not expose that endpoint publicly.

## Authentication

Mount a TOML file with the AT Protocol client and OIDC/GitHub providers (see
`README.md` and `scripts/auth-e2e.sh`) and point `SMUTJE_AUTH_CONFIG` at it.
Set `SMUTJE_PUBLIC_URL` to the public HTTPS origin: AT Protocol serves its
client metadata at `/oauth/client-metadata.json`, and the redirect URIs in the
config must match the public origin exactly. OIDC providers need their callback
`.../api/v1/auth/callback/oidc/<id>` registered with the identity provider.

Matrix login is an OIDC provider with `kind = "matrix"`: point it at a Matrix
Authentication Service (or a homeserver that exposes OIDC) and register the
callback `.../api/v1/auth/callback/oidc/matrix` with it.

```toml
[oidc.matrix]
id = "matrix"
name = "Matrix"
issuer = "https://auth.example.org/"
client_id = "smutje"
client_secret = "…"
redirect_uri = "https://your-host/api/v1/auth/callback/oidc/matrix"
kind = "matrix"
scopes = ["openid", "profile"]
```

The MXID from `sub` (or `preferred_username`) becomes the linked handle. A bare
localpart is never shown, because `ana` on one homeserver is not `ana` on
another; the default scopes omit `email`, which Matrix Authentication Service
does not offer. The login screen lists every configured provider, so no client
change is needed.

Once real login works, unset `SMUTJE_DEV_TOKEN` so the static development token
is rejected. Tokens are opaque; clients call `/api/v1/auth/refresh` to rotate.
Revoking a device in `/api/v1/devices` also revokes its tokens. Allowlists for
AT DIDs/handle domains and OIDC emails/domains live in the auth TOML.

## Web client

The wasm client is built with trunk during the image build and embedded in the
server binary; the slim runtime image needs no assets and no mount. The server
serves it at `/` with SPA fallback, on the same port as the API and the WebSocket.
`SMUTJE_WEB_DIR` overrides the embedded bundle at runtime (development only).
Set `SMUTJE_PUBLIC_URL` to the same public HTTPS origin so web login redirects
and the AT Protocol client metadata resolve correctly. For a separately hosted
dev build, add its origin to `SMUTJE_CORS_ORIGINS`.

## Terminals and the editor

Project terminals are PTYs spawned through the sandbox: with
`SMUTJE_SANDBOX_IMAGE` set the shell runs inside the project container via the
runtime's `exec -it`; otherwise it runs locally in the working copy with the
development warning. The server image needs a shell (Debian slim has `sh`), and
container terminals need the mounted runtime socket described above. Editor
completion/formatting/diagnostics use the same language servers as the agent, so
`rust-analyzer`/`gopls`/etc. must be present in the executor image.

## End-to-end test

```sh
bash scripts/e2e.sh
```

The script creates a temporary `.env` from `.env.example` if needed, builds and
starts the compose stack, waits for `/healthz` and `/readyz`, runs
`cargo run -p smutje-devcli -- e2e`, then tears the stack down with `down -v`.
On failure it prints the compose logs and exits non-zero.

## Licensing and source availability

Smutje is licensed under **AGPL-3.0-or-later**. If you run a modified version
of the server and let other people use the web UI over a network, the AGPL
(section 13) requires you to offer those users the corresponding source code.
Keep the source link working in your deployment (or provide the source in
another way that satisfies the license), and publish your modifications under
the same license.
