#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Web client acceptance: builds the wasm client with trunk, serves it from the
# Rust server, and verifies the SPA entry point plus fallback routing.
#
# Skips with a message when trunk is not installed.
#
# Usage: scripts/web-e2e.sh

set -Eeuo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

if ! command -v trunk >/dev/null 2>&1; then
  echo "trunk is not installed; skipping the web acceptance test" >&2
  exit 0
fi

base_url="${SMUTJE_WEB_URL:-http://127.0.0.1:18089}"
port="${base_url##*:}"
db_port="${SMUTJE_DB_PORT:-55441}"
token="${SMUTJE_DEV_TOKEN:-dev-token}"
timeout_s="${SMUTJE_E2E_TIMEOUT:-180}"
data_dir="$(mktemp -d -t smutje-web-e2e.XXXXXX)"
db_container="smutje-web-e2e-db-$$"
server_pid=""
dist="$repo_root/bins/client/dist"

runtime="docker"
command -v docker >/dev/null 2>&1 || runtime="podman"

cleanup() {
  local status=$?
  trap - EXIT INT TERM
  [[ -n "$server_pid" ]] && { kill "$server_pid" 2>/dev/null || true; wait "$server_pid" 2>/dev/null || true; }
  "$runtime" rm -f "$db_container" >/dev/null 2>&1 || true
  rm -rf "$data_dir"
  [[ $status -ne 0 ]] && echo "==> web e2e failed (exit $status)" >&2
  exit "$status"
}
trap cleanup EXIT INT TERM

if [[ "${SMUTJE_SKIP_WEB_BUILD:-0}" != "1" || ! -f "$dist/index.html" ]]; then
  echo "==> building the web client"
  (cd bins/client && trunk build --dist dist)
fi

[[ -f "$dist/index.html" ]] || { echo "dist/index.html missing" >&2; exit 1; }

echo "==> starting Postgres ($runtime) on port $db_port"
"$runtime" run -d --rm --name "$db_container" \
  -e POSTGRES_PASSWORD=smutje -e POSTGRES_USER=smutje -e POSTGRES_DB=smutje \
  -p "$db_port:5432" postgres:16-alpine >/dev/null
for _ in $(seq 1 60); do
  "$runtime" exec "$db_container" pg_isready -U smutje -d smutje >/dev/null 2>&1 && break
  sleep 1
done

echo "==> starting the server on $base_url with SMUTJE_WEB_DIR=$dist"
DATABASE_URL="postgres://smutje:smutje@127.0.0.1:${db_port}/smutje" \
SMUTJE_LISTEN="127.0.0.1:${port}" \
SMUTJE_DEV_TOKEN="$token" \
SMUTJE_SYNC=0 \
SMUTJE_WEB_DIR="$dist" \
SMUTJE_DATA_DIR="$data_dir" \
RUST_LOG="${RUST_LOG:-smutje_server=warn}" \
  cargo run -q -p smutje-server >"$data_dir/server.log" 2>&1 &
server_pid=$!

wait_for() {
  local url="$1" what="$2" deadline=$((SECONDS + timeout_s))
  until curl -fsS "$url" >/dev/null 2>&1; do
    if (( SECONDS >= deadline )); then
      echo "timed out after ${timeout_s}s waiting for $what ($url)" >&2
      tail -80 "$data_dir/server.log" >&2 || true
      return 1
    fi
    sleep 1
  done
}
echo "==> waiting for readiness"
wait_for "$base_url/healthz" "liveness"
wait_for "$base_url/readyz" "readiness"

echo "==> checking the web entry point and SPA fallback"
body=$(curl -fsS "$base_url/")
printf '%s' "$body" | grep -qi '<html' || { echo "index.html not served" >&2; exit 1; }
printf '%s' "$body" | grep -qi '<script' || { echo "script bootstrap missing from index.html" >&2; exit 1; }
fallback=$(curl -sS "$base_url/projects/does-not-exist")
printf '%s' "$fallback" | grep -qi '<html' || { echo "SPA fallback not served" >&2; exit 1; }
for asset in favicon.png apple-touch-icon.png smutje-emblem.png; do
  status=$(curl -sS -o /dev/null -w '%{http_code}' "$base_url/$asset")
  [[ "$status" == "200" ]] || { echo "asset $asset returned $status" >&2; exit 1; }
done

echo "==> web e2e passed"
