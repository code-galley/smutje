#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Agent acceptance test without a real LLM: starts Postgres and the server with
# a scripted mock provider, then runs `devcli agent-e2e`, which seeds a file,
# answers the permission prompts, and verifies the agent's edit.
#
# Usage:
#   scripts/agent-e2e.sh
#
# Environment:
#   SMUTJE_AGENT_URL      base URL (default http://127.0.0.1:18082)
#   SMUTJE_DEV_TOKEN      bearer token (default dev-token)
#   SMUTJE_DB_PORT        host port for Postgres (default 55435)
#   SMUTJE_E2E_TIMEOUT    seconds to wait for health (default 180)
#   DOCKER_HOST / CONTAINER_RUNTIME  honoured when starting Postgres

set -Eeuo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

base_url="${SMUTJE_AGENT_URL:-http://127.0.0.1:18082}"
port="${base_url##*:}"
db_port="${SMUTJE_DB_PORT:-55435}"
token="${SMUTJE_DEV_TOKEN:-dev-token}"
timeout_s="${SMUTJE_E2E_TIMEOUT:-180}"
data_dir="$(mktemp -d -t smutje-agent-e2e.XXXXXX)"
db_container="smutje-agent-e2e-db-$$"
server_pid=""

runtime="docker"
if ! command -v docker >/dev/null 2>&1; then
  runtime="podman"
fi

cleanup() {
  local status=$?
  trap - EXIT INT TERM
  if [[ -n "$server_pid" ]]; then
    kill "$server_pid" 2>/dev/null || true
    wait "$server_pid" 2>/dev/null || true
  fi
  "$runtime" rm -f "$db_container" >/dev/null 2>&1 || true
  rm -rf "$data_dir"
  if [[ $status -ne 0 ]]; then
    echo "==> agent e2e failed (exit $status)" >&2
  fi
  exit "$status"
}
trap cleanup EXIT INT TERM

echo "==> starting Postgres ($runtime) on port $db_port"
"$runtime" run -d --rm --name "$db_container" \
  -e POSTGRES_PASSWORD=smutje -e POSTGRES_USER=smutje -e POSTGRES_DB=smutje \
  -p "$db_port:5432" postgres:16-alpine >/dev/null

for _ in $(seq 1 60); do
  "$runtime" exec "$db_container" pg_isready -U smutje -d smutje >/dev/null 2>&1 && break
  sleep 1
done

echo "==> building the server"
cargo build -q -p smutje-server -p smutje-devcli

echo "==> starting the server on $base_url"
DATABASE_URL="postgres://smutje:smutje@127.0.0.1:${db_port}/smutje" \
SMUTJE_LISTEN="127.0.0.1:${port}" \
SMUTJE_DEV_TOKEN="$token" \
SMUTJE_MODEL="mock/mock-model" \
SMUTJE_MOCK_SCRIPT="$repo_root/tests/fixtures/mock-agent.json" \
SMUTJE_AUTO_APPROVE=0 \
SMUTJE_DATA_DIR="$data_dir" \
SMUTJE_PERMISSION_TIMEOUT=60 \
RUST_LOG="${RUST_LOG:-smutje_server=info}" \
  cargo run -q -p smutje-server >"$data_dir/server.log" 2>&1 &
server_pid=$!

wait_for() {
  local url="$1" what="$2"
  local deadline=$((SECONDS + timeout_s))
  until curl -fsS "$url" >/dev/null 2>&1; do
    if (( SECONDS >= deadline )); then
      echo "timed out after ${timeout_s}s waiting for $what ($url)" >&2
      echo "--- server log ---" >&2
      tail -50 "$data_dir/server.log" >&2 || true
      return 1
    fi
    sleep 1
  done
}

echo "==> waiting for readiness"
wait_for "$base_url/healthz" "liveness"
wait_for "$base_url/readyz" "readiness"

echo "==> running devcli agent-e2e"
cargo run -q -p smutje-devcli -- agent-e2e --url "$base_url" --token "$token" --require-file-diff

echo "==> agent e2e passed"
