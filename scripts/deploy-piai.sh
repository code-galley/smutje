#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Deploy Smutje to a remote Docker host from a clean checkout of HEAD.
#
#   scripts/deploy-piai.sh                 # piai, ~/workspace/smutje
#   HOST=other scripts/deploy-piai.sh
#
# The image is built off-host for the target platform (the Pi has neither the CPU
# nor the disk for a Rust release build), transferred with docker save/load, and
# run behind the host's existing Traefik. `.env` is generated once and left alone
# afterwards: re-running replaces the image and recreates the container but never
# rotates secrets.

set -euo pipefail

cd "$(dirname "$0")/.."

HOST="${HOST:-piai}"
DIR="${DIR:-workspace/smutje}"
PLATFORM="${PLATFORM:-linux/arm64}"
TAG="${TAG:-smutje-server:prod}"

if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
    echo "warning: the working tree has uncommitted changes; the image is built from HEAD only" >&2
fi

echo "==> exporting HEAD"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
git archive HEAD | tar -x -C "$tmp"

echo "==> building $TAG for $PLATFORM"
docker buildx build --platform "$PLATFORM" -f "$tmp/deploy/Containerfile" -t "$TAG" \
    --output type=docker "$tmp"

echo "==> transferring the image to $HOST"
docker save "$TAG" | gzip -1 | ssh "$HOST" 'gunzip | docker load'

echo "==> syncing the deployment files"
ssh "$HOST" "mkdir -p ~/$DIR"
scp -q "$tmp/deploy/piai/compose.yaml" "$tmp/deploy/piai/auth.toml" "$HOST:$DIR/"

echo "==> starting (secrets are generated on first run only)"
ssh "$HOST" "DIR='$DIR' bash -s" <<'REMOTE'
set -euo pipefail
cd ~/"$DIR"
if [ ! -f .env ]; then
    umask 077
    {
        echo "POSTGRES_PASSWORD=$(openssl rand -hex 24)"
        echo "SMUTJE_DEV_TOKEN=$(openssl rand -hex 24)"
        # `SecretCipher::from_base64`: the value is decoded, so it must be the
        # base64 of 32 bytes (44 chars), not 32 hex characters.
        echo "SMUTJE_ENCRYPTION_KEY=$(openssl rand -base64 32)"
        echo "RUST_LOG=info"
    } > .env
    echo "    wrote a new .env"
fi
docker compose up -d
REMOTE

echo "==> verifying inside the host"
ssh "$HOST" "DIR='$DIR' bash -s" <<'REMOTE'
# `--wait` returns non-zero when a container is not healthy, so a crash-looping
# server cannot be reported as a successful deploy (it was, once: the key was the
# wrong shape and the old loop swallowed every failed exec).
set -euo pipefail
cd ~/"$DIR"
if ! docker compose up -d --wait; then
    echo "the stack did not become healthy; last log lines:" >&2
    docker compose logs server --tail=30 >&2 || true
    exit 1
fi
docker compose ps
# `< /dev/null` is load-bearing: `docker compose exec -T` still reads stdin, and
# this script is being piped to `bash -s` — the first exec would swallow the rest
# of the checks and `bash` would exit 0. That is how a crash-looping server was
# once reported as a successful deploy.
docker compose exec -T server jj --version < /dev/null | head -1
docker compose exec -T server curl -fsS http://127.0.0.1:8080/healthz < /dev/null >/dev/null
echo "    healthz ok"
echo -n "    providers: "
docker compose exec -T server curl -fsS http://127.0.0.1:8080/api/v1/auth/providers < /dev/null
echo ""
# Routing is testable before DNS exists: Traefik already answers for the Host.
code=$(curl -sk -o /dev/null -w '%{http_code}' --resolve smutje.sys-tem.org:443:127.0.0.1     https://smutje.sys-tem.org/healthz || true)
echo "    traefik route: ${code:-no answer} (200 once the certificate exists)"
REMOTE

echo "==> deployed. https://smutje.sys-tem.org needs a DNS record: smutje CNAME dyn.sys-tem.org"
