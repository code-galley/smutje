#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Editor + terminal acceptance:
#   - rust-analyzer diagnostics for a broken Rust file,
#   - completion after `s.` returning String methods,
#   - formatting edits,
#   - a PTY terminal in the project running a command over the WebSocket.
#
# Requires `rust-analyzer`. Skips with a message when it is unavailable.
#
# Usage: scripts/editor-e2e.sh

set -Eeuo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

if ! command -v rust-analyzer >/dev/null 2>&1 || ! rust-analyzer --version >/dev/null 2>&1; then
  echo "rust-analyzer is not runnable; skipping the editor acceptance test" >&2
  exit 0
fi

base_url="${SMUTJE_EDITOR_URL:-http://127.0.0.1:18090}"
port="${base_url##*:}"
db_port="${SMUTJE_DB_PORT:-55442}"
token="${SMUTJE_DEV_TOKEN:-dev-token}"
timeout_s="${SMUTJE_E2E_TIMEOUT:-180}"
data_dir="$(mktemp -d -t smutje-editor-e2e.XXXXXX)"
db_container="smutje-editor-e2e-db-$$"
server_pid=""

runtime="docker"
command -v docker >/dev/null 2>&1 || runtime="podman"

export SMUTJE_URL="$base_url"
export SMUTJE_DEV_TOKEN="$token"
devcli="$repo_root/target/debug/smutje-devcli"

cleanup() {
  local status=$?
  trap - EXIT INT TERM
  [[ -n "$server_pid" ]] && { kill "$server_pid" 2>/dev/null || true; wait "$server_pid" 2>/dev/null || true; }
  "$runtime" rm -f "$db_container" >/dev/null 2>&1 || true
  rm -rf "$data_dir"
  [[ $status -ne 0 ]] && echo "==> editor e2e failed (exit $status)" >&2
  exit "$status"
}
trap cleanup EXIT INT TERM

json() { python3 -c "import json,sys; v=json.load(sys.stdin); print(v$1)"; }
jsonlen() { python3 -c "import json,sys; print(len(json.load(sys.stdin)$1))"; }

echo "==> building server, devcli, and mock MCP server"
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
SMUTJE_SYNC=0 \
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

echo "==> creating the Rust project"
project=$("$devcli" create-project --name "editor-e2e-$(date +%s)")
project_id=$(printf '%s' "$project" | json '["id"]')
"$devcli" file-write --project "$project_id" --path Cargo.toml \
  --content $'[package]\nname = "editor-e2e"\nversion = "0.1.0"\nedition = "2021"\n' >/dev/null
"$devcli" file-write --project "$project_id" --path src/lib.rs \
  --content $'pub fn f() -> i32 { "no" }\n' >/dev/null

post_lsp() { # endpoint json
  curl -sS -X POST -H "authorization: Bearer $token" -H 'content-type: application/json' \
    -d "$2" "$base_url/api/v1/projects/$project_id/lsp/$1"
}

echo "==> waiting for rust-analyzer diagnostics"
diagnostics='{"items":[]}'
for _ in $(seq 1 120); do
  diagnostics=$(post_lsp diagnostics '{"path":"src/lib.rs"}')
  count=$(printf '%s' "$diagnostics" | jsonlen '["items"]')
  (( count > 0 )) && break
  sleep 1
done
count=$(printf '%s' "$diagnostics" | jsonlen '["items"]')
[[ "$count" -gt 0 ]] || { echo "no diagnostics returned: $diagnostics" >&2; exit 1; }

echo "==> waiting for completion after 's.'"
completion='{"items":[]}'
for _ in $(seq 1 120); do
  completion=$(post_lsp completion '{"path":"src/lib.rs","content":"pub fn f() -> i32 { \"no\" }\npub fn g() { let s = String::new(); s.\n}\n","position":{"line":1,"character":38}}')
  count=$(printf '%s' "$completion" | jsonlen '["items"]')
  (( count > 0 )) && break
  sleep 1
done
labels=$(printf '%s' "$completion" | json '["items"]')
[[ "$labels" == *"push_str"* || "$labels" == *"len"* || "$labels" == *"as_str"* ]] || {
  echo "unexpected completions: $completion" >&2
  exit 1
}

echo "==> checking formatting edits"
format='{"edits":[]}'
for _ in $(seq 1 60); do
  format=$(post_lsp format '{"path":"src/format.rs","content":"fn  main( ){ }\n"}')
  count=$(printf '%s' "$format" | jsonlen '["edits"]')
  (( count > 0 )) && break
  sleep 1
done
count=$(printf '%s' "$format" | jsonlen '["edits"]')
[[ "$count" -gt 0 ]] || { echo "no formatting edits: $format" >&2; exit 1; }

echo "==> running a command in a project terminal"
"$devcli" terminal-e2e --project "$project_id"

echo "==> editor e2e passed (project $project_id)"
