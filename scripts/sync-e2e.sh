#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Jujutsu sync acceptance test:
#   1. server initialises a project repo and pushes a base checkpoint,
#   2. a second executor clones the authoritative remote and pushes a change,
#   3. the server makes a conflicting local change and fetches/rebases,
#   4. the conflict is reported over REST, resolved, checkpointed, and the
#      second executor sees the resolution after fetching.
#
# Requires `jj` (0.34.x) and `git`. Skips with a message when jj is missing.
#
# Usage: scripts/sync-e2e.sh

set -Eeuo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

if ! command -v jj >/dev/null 2>&1 || ! jj --version >/dev/null 2>&1; then
  echo "jj is not installed; skipping the sync acceptance test" >&2
  exit 0
fi

base_url="${SMUTJE_SYNC_URL:-http://127.0.0.1:18087}"
port="${base_url##*:}"
db_port="${SMUTJE_DB_PORT:-55439}"
token="${SMUTJE_DEV_TOKEN:-dev-token}"
timeout_s="${SMUTJE_E2E_TIMEOUT:-180}"
data_dir="$(mktemp -d -t smutje-sync-e2e.XXXXXX)"
client_dir="$(mktemp -d -t smutje-sync-client.XXXXXX)"
db_container="smutje-sync-e2e-db-$$"
server_pid=""

runtime="docker"
command -v docker >/dev/null 2>&1 || runtime="podman"

export JJ_CONFIG="$data_dir/jjconfig.toml"
cat >"$JJ_CONFIG" <<'EOF'
[user]
name = "Smutje E2E"
email = "smutje@example.invalid"
EOF

export SMUTJE_URL="$base_url"
export SMUTJE_DEV_TOKEN="$token"
devcli="$repo_root/target/debug/smutje-devcli"

cleanup() {
  local status=$?
  trap - EXIT INT TERM
  [[ -n "$server_pid" ]] && { kill "$server_pid" 2>/dev/null || true; wait "$server_pid" 2>/dev/null || true; }
  "$runtime" rm -f "$db_container" >/dev/null 2>&1 || true
  rm -rf "$data_dir" "$client_dir"
  [[ $status -ne 0 ]] && echo "==> sync e2e failed (exit $status)" >&2
  exit "$status"
}
trap cleanup EXIT INT TERM

json() { python3 -c "import json,sys; print(json.load(sys.stdin)$1)"; }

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
SMUTJE_SYNC=1 \
SMUTJE_DATA_DIR="$data_dir" \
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

echo "==> creating the project and base checkpoint"
project=$("$devcli" create-project --name "sync-e2e-$(date +%s)")
project_id=$(printf '%s' "$project" | json '["id"]')
"$devcli" file-write --project "$project_id" --path f.txt --content base >/dev/null
"$devcli" sync-checkpoint --project "$project_id" --message base >/dev/null

status=$("$devcli" sync-status --project "$project_id")
remote=$(printf '%s' "$status" | json '["remote"]')
initialized=$(printf '%s' "$status" | json '["initialized"]')
[[ "$initialized" == "True" ]] || { echo "sync not initialized: $status" >&2; exit 1; }

echo "==> second executor clones $remote"
second="$client_dir/second"
jj git clone "$remote" "$second" >/dev/null 2>&1
(
  cd "$second"
  echo from-b > f.txt
  jj describe -m "change from second executor" >/dev/null
  jj bookmark set main -r @ >/dev/null
  jj git push --remote origin --bookmark main >/dev/null
)

echo "==> server makes a conflicting local change and fetches"
"$devcli" file-write --project "$project_id" --path f.txt --content from-server >/dev/null
"$devcli" sync-snapshot --project "$project_id" >/dev/null
"$devcli" sync-fetch --project "$project_id" >/dev/null
status=$("$devcli" sync-status --project "$project_id")
conflicts=$(printf '%s' "$status" | json '["conflicts"]')
if [[ "$conflicts" == "[]" ]]; then
  echo "expected a merge conflict after rebasing onto the second executor's change" >&2
  echo "$status" >&2
  exit 1
fi
echo "==> conflict reported: $(printf '%s' "$status" | json '["conflicts"][0]["path"]')"

echo "==> resolving the conflict and pushing"
"$devcli" file-write --project "$project_id" --path f.txt --content resolved >/dev/null
"$devcli" sync-snapshot --project "$project_id" >/dev/null
status=$("$devcli" sync-status --project "$project_id")
conflicts=$(printf '%s' "$status" | json '["conflicts"]')
[[ "$conflicts" == "[]" ]] || { echo "conflict not cleared: $status" >&2; exit 1; }
"$devcli" sync-checkpoint --project "$project_id" --message resolved >/dev/null

echo "==> second executor fetches the resolution"
(
  cd "$second"
  jj git fetch >/dev/null 2>&1
  resolved=$(jj file show -r main@origin f.txt)
  [[ "$resolved" == "resolved" ]] || { echo "second executor saw '$resolved', expected 'resolved'" >&2; exit 1; }
)

echo "==> importing an external Git repository"
upstream="$client_dir/upstream"
git init -q --initial-branch=master "$upstream"
printf 'imported\n' >"$upstream/README.md"
(
  cd "$upstream"
  git add README.md
  git -c commit.gpgsign=false -c user.name="Smutje E2E" -c user.email="smutje@example.invalid" commit -qm "initial"
)
imported=$("$devcli" create-project --name "imported-$(date +%s)" --git-url "$upstream")
imported_id=$(printf '%s' "$imported" | json '["id"]')
tree=$(curl -sS -H "authorization: Bearer $token" "$base_url/api/v1/projects/$imported_id/tree")
imported_name=$(printf '%s' "$tree" | python3 -c 'import json,sys; entries=json.load(sys.stdin)["entries"]; print([e["name"] for e in entries])')
[[ "$imported_name" == *"README.md"* ]] || { echo "imported tree missing README.md: $tree" >&2; exit 1; }

echo "==> sync e2e passed"
