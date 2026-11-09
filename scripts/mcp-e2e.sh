#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# MCP acceptance test: starts Postgres, the server with a scripted model, and a
# local stdio MCP server, then verifies that the agent can call a namespaced MCP
# tool through the permission flow.
#
# Usage: scripts/mcp-e2e.sh

set -Eeuo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

base_url="${SMUTJE_MCP_URL:-http://127.0.0.1:18085}"
port="${base_url##*:}"
db_port="${SMUTJE_DB_PORT:-55437}"
token="${SMUTJE_DEV_TOKEN:-dev-token}"
timeout_s="${SMUTJE_E2E_TIMEOUT:-180}"
data_dir="$(mktemp -d -t smutje-mcp-e2e.XXXXXX)"
db_container="smutje-mcp-e2e-db-$$"
server_pid=""

runtime="docker"
command -v docker >/dev/null 2>&1 || runtime="podman"

cleanup() {
  local status=$?
  trap - EXIT INT TERM
  [[ -n "$server_pid" ]] && { kill "$server_pid" 2>/dev/null || true; wait "$server_pid" 2>/dev/null || true; }
  "$runtime" rm -f "$db_container" >/dev/null 2>&1 || true
  rm -rf "$data_dir"
  [[ $status -ne 0 ]] && echo "==> mcp e2e failed (exit $status)" >&2
  exit "$status"
}
trap cleanup EXIT INT TERM

echo "==> building server, devcli, and mock MCP server"
cargo build -q -p smutje-server -p smutje-devcli -p smutje-mock-mcp
mock_mcp="$repo_root/target/debug/smutje-mock-mcp"
[[ -x "$mock_mcp" ]] || { echo "mock MCP binary missing at $mock_mcp" >&2; exit 1; }

cat >"$data_dir/opencode.json" <<EOF
{
  "mcp": {
    "mock": {
      "type": "local",
      "command": ["$mock_mcp"]
    }
  }
}
EOF

echo "==> starting Postgres ($runtime) on port $db_port"
"$runtime" run -d --rm --name "$db_container" \
  -e POSTGRES_PASSWORD=smutje -e POSTGRES_USER=smutje -e POSTGRES_DB=smutje \
  -p "$db_port:5432" postgres:16-alpine >/dev/null
for _ in $(seq 1 60); do
  "$runtime" exec "$db_container" pg_isready -U smutje -d smutje >/dev/null 2>&1 && break
  sleep 1
done

echo "==> starting the server on $base_url"
DATABASE_URL="postgres://smutje:smutje@127.0.0.1:${db_port}/smutje" \
SMUTJE_LISTEN="127.0.0.1:${port}" \
SMUTJE_DEV_TOKEN="$token" \
SMUTJE_MODEL="mock/mock-model" \
SMUTJE_MOCK_SCRIPT="$repo_root/tests/fixtures/mock-mcp.json" \
SMUTJE_AUTO_APPROVE=0 \
SMUTJE_DATA_DIR="$data_dir" \
SMUTJE_PERMISSION_TIMEOUT=60 \
RUST_LOG="${RUST_LOG:-smutje_server=info}" \
  cargo run -q -p smutje-server >"$data_dir/server.log" 2>&1 &
server_pid=$!

wait_for() {
  local url="$1" what="$2" deadline=$((SECONDS + timeout_s))
  until curl -fsS "$url" >/dev/null 2>&1; do
    if (( SECONDS >= deadline )); then
      echo "timed out after ${timeout_s}s waiting for $what" >&2
      tail -50 "$data_dir/server.log" >&2 || true
      return 1
    fi
    sleep 1
  done
}
echo "==> waiting for readiness"
wait_for "$base_url/healthz" "liveness"
wait_for "$base_url/readyz" "readiness"

echo "==> running devcli agent-e2e with an MCP tool call"
cargo run -q -p smutje-devcli -- agent-e2e \
  --url "$base_url" \
  --token "$token" \
  --path hello.txt \
  --content hello \
  --expected-content hello \
  --prompt "Call the MCP echo tool with the text 'hello mcp'." \
  --config-file "$data_dir/opencode.json" \
  --expect-tool-output "echo: hello mcp"

echo "==> mcp e2e passed"
