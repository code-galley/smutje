#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# LSP acceptance test: starts Postgres and the server with a scripted model,
# seeds a small Rust crate, lets the agent write a type error, and verifies that
# rust-analyzer diagnostics are appended to the tool result.
#
# Usage: scripts/lsp-e2e.sh

set -Eeuo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

base_url="${SMUTJE_LSP_URL:-http://127.0.0.1:18086}"
port="${base_url##*:}"
db_port="${SMUTJE_DB_PORT:-55438}"
token="${SMUTJE_DEV_TOKEN:-dev-token}"
timeout_s="${SMUTJE_E2E_TIMEOUT:-180}"
data_dir="$(mktemp -d -t smutje-lsp-e2e.XXXXXX)"
db_container="smutje-lsp-e2e-db-$$"
server_pid=""

if ! command -v rust-analyzer >/dev/null 2>&1; then
  echo "rust-analyzer is not installed; skipping the LSP acceptance test" >&2
  exit 0
fi

runtime="docker"
command -v docker >/dev/null 2>&1 || runtime="podman"

cleanup() {
  local status=$?
  trap - EXIT INT TERM
  [[ -n "$server_pid" ]] && { kill "$server_pid" 2>/dev/null || true; wait "$server_pid" 2>/dev/null || true; }
  "$runtime" rm -f "$db_container" >/dev/null 2>&1 || true
  rm -rf "$data_dir"
  [[ $status -ne 0 ]] && echo "==> lsp e2e failed (exit $status)" >&2
  exit "$status"
}
trap cleanup EXIT INT TERM

cat >"$data_dir/opencode.json" <<'EOF'
{
  "lsp": {
    "rust-analyzer": {
      "diagnosticsTimeoutMs": 20000
    }
  }
}
EOF

echo "==> building server and devcli"
cargo build -q -p smutje-server -p smutje-devcli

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
SMUTJE_MOCK_SCRIPT="$repo_root/tests/fixtures/mock-lsp.json" \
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
      tail -80 "$data_dir/server.log" >&2 || true
      return 1
    fi
    sleep 1
  done
}
echo "==> waiting for readiness"
wait_for "$base_url/healthz" "liveness"
wait_for "$base_url/readyz" "readiness"

echo "==> running devcli agent-e2e expecting rust-analyzer diagnostics"
cargo run -q -p smutje-devcli -- agent-e2e \
  --url "$base_url" \
  --token "$token" \
  --require-file-diff \
  --path src/lib.rs \
  --content 'pub fn f() -> i32 { "no" }' \
  --expected-content 'pub fn f() -> i32 { "no" }' \
  --prompt "Write src/lib.rs with pub fn f() -> i32 { \"no\" }." \
  --cargo \
  --config-file "$data_dir/opencode.json" \
  --expect-tool-output "Language server diagnostics"

echo "==> lsp e2e passed"
