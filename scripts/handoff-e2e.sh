#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Executor handoff acceptance test (spec Phase 9).
#
# Drives a real executor over HTTP against a live server, which is exactly
# what the desktop client's executor role does:
#   1. Sign in twice through the mock OIDC server to get two device-bound
#      tokens — one executor, one impostor.
#   2. Register the executor and check that the switcher lists it.
#   3. Move a session onto it and verify the recorded handoff steps.
#   4. Write to the session as the executor; verify the impostor cannot.
#   5. Fetch provider secrets as the executor; verify a controller cannot.
#   6. Stop heartbeating and watch the reaper hand the session back to the
#      server with a warning about the last checkpoint.
#
# Usage: scripts/handoff-e2e.sh
#
# Build commands honour $CARGO so the repository's mbx wrapper can be used
# locally (CARGO=mbx scripts/handoff-e2e.sh) while CI keeps plain cargo.

set -Eeuo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

# mbx resolves its own cargo from $CARGO, so forwarding "mbx" would make it
# invoke itself. Keep the wrapper in a private variable instead.
cargo_cmd="${CARGO:-cargo}"
unset CARGO
base_url="${SMUTJE_HANDOFF_URL:-http://127.0.0.1:18090}"
port="${base_url##*:}"
db_port="${SMUTJE_DB_PORT:-55442}"
mock_port="${MOCK_AUTH_PORT:-19002}"
mock_url="http://127.0.0.1:${mock_port}"
timeout_s="${SMUTJE_E2E_TIMEOUT:-180}"
# Short enough that the reaper fires inside the test, long enough that a slow
# machine does not retire the executor while it is still being used.
executor_timeout="${SMUTJE_EXECUTOR_TIMEOUT:-6}"
data_dir="$(mktemp -d -t smutje-handoff-e2e.XXXXXX)"
db_container="smutje-handoff-e2e-db-$$"
server_pid=""
mock_pid=""

runtime="docker"
command -v docker >/dev/null 2>&1 || runtime="podman"

cleanup() {
  local status=$?
  trap - EXIT INT TERM
  [[ -n "$server_pid" ]] && { kill "$server_pid" 2>/dev/null || true; wait "$server_pid" 2>/dev/null || true; }
  [[ -n "$mock_pid" ]] && { kill "$mock_pid" 2>/dev/null || true; wait "$mock_pid" 2>/dev/null || true; }
  "$runtime" rm -f "$db_container" >/dev/null 2>&1 || true
  if [[ $status -ne 0 ]]; then
    echo "==> handoff e2e failed (exit $status)" >&2
    tail -40 "$data_dir/server.log" >&2 || true
  fi
  rm -rf "$data_dir"
  exit "$status"
}
trap cleanup EXIT INT TERM

# Extracts a value from a JSON response. A non-JSON body (an error page, an
# empty 404) is reported with its text rather than a decoder traceback, so a
# failing step says what the server actually returned.
json() {
  python3 -c "
import json, sys
raw = sys.stdin.read()
try:
    v = json.loads(raw)
except json.JSONDecodeError:
    sys.stderr.write('expected JSON, got: ' + raw[:400] + chr(10))
    raise SystemExit(1)
print(v$1)
"
}

cat >"$data_dir/auth.toml" <<EOF
[oidc.mock]
id = "mock"
name = "Mock OIDC"
issuer = "$mock_url/oidc"
client_id = "smutje"
client_secret = "secret"
redirect_uri = "$base_url/api/v1/auth/callback/oidc/mock"
scopes = ["openid", "profile", "email"]
allow_http = true
kind = "oidc"
EOF

echo "==> building mock auth and server"
"$cargo_cmd" build -q -p smutje-mock-auth -p smutje-server

echo "==> starting the mock authorization server on $mock_url"
MOCK_AUTH_BIND="127.0.0.1:${mock_port}" \
MOCK_AUTH_PUBLIC_URL="$mock_url" \
RUST_LOG="${RUST_LOG:-warn}" \
  "$cargo_cmd" run -q -p smutje-mock-auth >"$data_dir/mock-auth.log" 2>&1 &
mock_pid=$!

wait_for() {
  local url="$1" what="$2" deadline=$((SECONDS + timeout_s))
  until curl -fsS "$url" >/dev/null 2>&1; do
    if (( SECONDS >= deadline )); then
      echo "timed out after ${timeout_s}s waiting for $what ($url)" >&2
      return 1
    fi
    sleep 1
  done
}
wait_for "$mock_url/oidc/.well-known/openid-configuration" "mock OIDC discovery"

echo "==> starting Postgres ($runtime) on port $db_port"
"$runtime" run -d --rm --name "$db_container" \
  -e POSTGRES_PASSWORD=smutje -e POSTGRES_USER=smutje -e POSTGRES_DB=smutje \
  -p "$db_port:5432" postgres:16-alpine >/dev/null
for _ in $(seq 1 60); do
  "$runtime" exec "$db_container" pg_isready -U smutje -d smutje >/dev/null 2>&1 && break
  sleep 1
done

echo "==> starting the server on $base_url (executor timeout ${executor_timeout}s)"
DATABASE_URL="postgres://smutje:smutje@127.0.0.1:${db_port}/smutje" \
SMUTJE_LISTEN="127.0.0.1:${port}" \
SMUTJE_DEV_TOKEN="dev-token" \
SMUTJE_SYNC=1 \
SMUTJE_EXECUTOR_TIMEOUT="$executor_timeout" \
SMUTJE_EXECUTOR_FALLBACK=1 \
SMUTJE_AUTH_CONFIG="$data_dir/auth.toml" \
SMUTJE_PUBLIC_URL="$base_url" \
SMUTJE_DATA_DIR="$data_dir" \
RUST_LOG="${RUST_LOG:-smutje_server=info}" \
RUST_BACKTRACE=0 \
  "$cargo_cmd" run -q -p smutje-server >"$data_dir/server.log" 2>&1 &
server_pid=$!

wait_for "$base_url/healthz" "liveness"
wait_for "$base_url/readyz" "readiness"

# Signs in through the mock OIDC server and echoes "<access_token> <device_id>".
login() {
  local name="$1" platform="$2"
  local start url callback redirect code session
  start=$(curl -sS -X POST -H 'content-type: application/json' \
    -d "{\"device\":{\"name\":\"$name\",\"platform\":\"$platform\"},\"app_redirect\":\"$base_url/\"}" \
    "$base_url/api/v1/auth/oidc/mock/start")
  url=$(printf '%s' "$start" | json '["authorization_url"]')
  callback=$(curl -sS -o /dev/null -w '%{redirect_url}' "$url")
  redirect=$(curl -sS -o /dev/null -w '%{redirect_url}' "$callback")
  code=$(python3 -c "import sys,urllib.parse; print(urllib.parse.parse_qs(urllib.parse.urlparse(sys.argv[1]).query)['login_code'][0])" "$redirect")
  session=$(curl -sS -X POST -H 'content-type: application/json' \
    -d "{\"code\":\"$code\"}" "$base_url/api/v1/auth/exchange")
  printf '%s %s' \
    "$(printf '%s' "$session" | json '["access_token"]')" \
    "$(printf '%s' "$session" | json '["device"]["id"]')"
}

echo "==> signing in as the executor device and as a second device"
read -r exec_token exec_device <<<"$(login desktop macos)"
read -r other_token other_device <<<"$(login laptop linux)"
echo "    executor device $exec_device"

echo "==> a controller cannot fetch secrets before registering"
status=$(curl -sS -o /dev/null -w '%{http_code}' \
  -H "authorization: Bearer $exec_token" "$base_url/api/v1/executors/secrets")
[[ "$status" == "409" ]] || { echo "secrets before registration returned $status, expected 409" >&2; exit 1; }

echo "==> registering the executor"
register=$(curl -sS -X POST -H "authorization: Bearer $exec_token" \
  -H 'content-type: application/json' \
  -d '{"capabilities":{"can_execute":true,"has_shell":true,"has_lsp":true,"has_mcp":true},"runtime":["podman","jj"],"max_sessions":2}' \
  "$base_url/api/v1/executors/register")
reported_timeout=$(printf '%s' "$register" | json '["timeout_seconds"]')
[[ "$reported_timeout" == "$executor_timeout" ]] || {
  echo "register reported timeout $reported_timeout, expected $executor_timeout" >&2; exit 1; }

echo "==> the switcher lists the server and the executor"
curl -sS -H "authorization: Bearer $exec_token" "$base_url/api/v1/executors" \
  >"$data_dir/listing.json"
python3 - "$exec_device" "$data_dir/listing.json" <<'PY' || exit 1
import json, sys
device = sys.argv[1]
items = json.load(open(sys.argv[2]))["items"]
server = [i for i in items if "device_id" not in i]
mine = [i for i in items if i.get("device_id") == device]
assert server and server[0]["state"] == "online", "the server executor must always be listed online"
assert mine, f"registered device {device} is missing from the listing"
assert mine[0]["state"] == "online", f"registered device is {mine[0]['state']}"
assert mine[0]["runtime"] == ["podman", "jj"], mine[0]["runtime"]
assert mine[0]["capabilities"]["can_execute"] is True
PY

echo "==> creating a project and a session"
project_id=$(curl -sS -X POST -H "authorization: Bearer $exec_token" \
  -H 'content-type: application/json' -d '{"name":"handoff"}' \
  "$base_url/api/v1/projects" | json '["id"]')
session_id=$(curl -sS -X POST -H "authorization: Bearer $exec_token" \
  -H 'content-type: application/json' \
  -d "{\"project_id\":\"$project_id\",\"title\":\"move me\"}" \
  "$base_url/api/v1/sessions" | json '["id"]')

echo "==> moving the session onto the executor"
moved=$(curl -sS -X POST -H "authorization: Bearer $exec_token" \
  -H 'content-type: application/json' \
  -d "{\"target\":{\"kind\":\"device\",\"device_id\":\"$exec_device\"}}" \
  "$base_url/api/v1/sessions/$session_id/executor")
assigned=$(printf '%s' "$moved" | json '["executor_device_id"]')
[[ "$assigned" == "$exec_device" ]] || { echo "session assigned to $assigned" >&2; exit 1; }

echo "==> the handoff recorded every step in order"
curl -sS -H "authorization: Bearer $exec_token" \
  "$base_url/api/v1/sessions/$session_id/events" >"$data_dir/events.json"
python3 - "$data_dir/events.json" <<'PY' || exit 1
import json, sys
want = ["pausing", "pushing", "pulling", "starting"]
steps, done = [], False
for event in json.load(open(sys.argv[1]))["items"]:
    payload = event["payload"]
    if payload.get("type") != "handoff_progress":
        continue
    progress = payload["progress"]
    if progress["state"] == "running":
        steps.append(progress["step"])
    elif progress["state"] == "done":
        done = True
assert steps == want, f"steps {steps} != {want}"
assert done, "the handoff never reported done"
PY

echo "==> the controller continues the session; the executor is now the one with work"
curl -sS -o /dev/null -X POST -H "authorization: Bearer $exec_token" \
  -H 'content-type: application/json' \
  -d '{"text":"continue on the executor"}' \
  "$base_url/api/v1/sessions/$session_id/messages"

echo "==> the heartbeat returns the assignment"
curl -sS -X POST -H "authorization: Bearer $exec_token" \
  -H 'content-type: application/json' -d '{"load":0.25,"sessions":[]}' \
  "$base_url/api/v1/executors/heartbeat" >"$data_dir/beat.json"
python3 - "$session_id" "$data_dir/beat.json" <<'PY' || exit 1
import json, sys
sessions = json.load(open(sys.argv[2]))["sessions"]
assert sys.argv[1] in sessions, f"heartbeat did not assign the session: {sessions}"
PY

echo "==> the executor can write to its session"
append_status=$(curl -sS -o "$data_dir/message.json" -w '%{http_code}' \
  -X POST -H "authorization: Bearer $exec_token" \
  -H 'content-type: application/json' \
  -d '{"role":"assistant","parts":[{"type":"text","id":"00000000-0000-0000-0000-00000000beef","text":"ahoy from the executor"}]}' \
  "$base_url/api/v1/executors/sessions/$session_id/messages")
[[ "$append_status" == "200" ]] || {
  echo "append returned $append_status: $(cat "$data_dir/message.json")" >&2; exit 1; }
message_id=$(json '["id"]' <"$data_dir/message.json")

status=$(curl -sS -o /dev/null -w '%{http_code}' -X PATCH \
  -H "authorization: Bearer $exec_token" -H 'content-type: application/json' \
  -d '{"status":"active"}' "$base_url/api/v1/executors/sessions/$session_id/status")
[[ "$status" == "200" ]] || { echo "status update returned $status" >&2; exit 1; }

echo "==> an answered session is no longer handed out as work"
curl -sS -X POST -H "authorization: Bearer $exec_token" \
  -H 'content-type: application/json' -d '{"sessions":[]}' \
  "$base_url/api/v1/executors/heartbeat" >"$data_dir/beat2.json"
python3 - "$session_id" "$data_dir/beat2.json" <<'PY' || exit 1
import json, sys
sessions = json.load(open(sys.argv[2]))["sessions"]
assert sys.argv[1] not in sessions, f"the answered session is still assigned: {sessions}"
PY

echo "==> a different executor cannot write to that session"
curl -sS -o /dev/null -X POST -H "authorization: Bearer $other_token" \
  -H 'content-type: application/json' \
  -d '{"capabilities":{"can_execute":true,"has_shell":true,"has_lsp":true,"has_mcp":true}}' \
  "$base_url/api/v1/executors/register"
status=$(curl -sS -o /dev/null -w '%{http_code}' -X POST \
  -H "authorization: Bearer $other_token" -H 'content-type: application/json' \
  -d '{"role":"assistant","parts":[]}' \
  "$base_url/api/v1/executors/sessions/$session_id/messages")
[[ "$status" == "409" ]] || { echo "the impostor got $status, expected 409" >&2; exit 1; }

echo "==> a registered executor can fetch provider secrets"
status=$(curl -sS -o /dev/null -w '%{http_code}' \
  -H "authorization: Bearer $exec_token" "$base_url/api/v1/executors/secrets")
[[ "$status" == "200" ]] || { echo "secrets returned $status" >&2; exit 1; }

echo "==> the dev token is not a device and cannot be an executor"
status=$(curl -sS -o /dev/null -w '%{http_code}' -X POST \
  -H "authorization: Bearer dev-token" -H 'content-type: application/json' \
  -d '{"capabilities":{"can_execute":true,"has_shell":true,"has_lsp":true,"has_mcp":true}}' \
  "$base_url/api/v1/executors/register")
[[ "$status" == "400" ]] || { echo "dev-token registration returned $status" >&2; exit 1; }

# The point of serving Git over HTTP is that an executor on another machine
# can reach the project at all; a clone from a scratch directory with no
# filesystem access to the server's data dir is the closest check available
# without a second host.
if command -v jj >/dev/null 2>&1 && command -v git >/dev/null 2>&1; then
  echo "==> cloning the project over Git smart HTTP"
  git_url="$base_url/api/v1/projects/$project_id/git"
  clone_dir="$data_dir/clone"

  advertised=$(curl -sS -u "executor:$exec_token" \
    -o "$data_dir/refs" -w '%{http_code}' \
    "$git_url/info/refs?service=git-upload-pack")
  [[ "$advertised" == "200" ]] || {
    echo "info/refs returned $advertised: $(cat "$data_dir/refs")" >&2; exit 1; }
  # The advertisement opens with a pkt-line naming the service: four hex
  # length digits, the header, then a flush packet.
  head -c 33 "$data_dir/refs" | grep -q '^001e# service=git-upload-pack' || {
    echo "advertisement is not a smart-protocol header: $(head -c 80 "$data_dir/refs")" >&2
    exit 1; }

  # Credentials go in the header, never in the URL, so the token is not
  # written into the clone's git config.
  auth_header="Authorization: Basic $(printf 'executor:%s' "$exec_token" | base64 | tr -d '\n')"
  git -c "http.extraHeader=$auth_header" clone -q "$git_url" "$clone_dir" 2>"$data_dir/clone.log" || {
    echo "git clone failed:" >&2; cat "$data_dir/clone.log" >&2; exit 1; }
  [[ -d "$clone_dir/.git" ]] || { echo "clone produced no repository" >&2; exit 1; }
  grep -rq "$exec_token" "$clone_dir/.git/config" && {
    echo "the access token leaked into the clone's git config" >&2; exit 1; }
  echo "    cloned $(git -C "$clone_dir" rev-list --count HEAD 2>/dev/null || echo 0) commits"

  echo "==> an unauthenticated clone is refused"
  anon=$(curl -sS -o /dev/null -w '%{http_code}' "$git_url/info/refs?service=git-upload-pack")
  [[ "$anon" == "401" ]] || { echo "anonymous info/refs returned $anon" >&2; exit 1; }

  echo "==> a bad service name is refused"
  bad=$(curl -sS -o /dev/null -w '%{http_code}' -u "executor:$exec_token" \
    "$git_url/info/refs?service=git-daemon")
  [[ "$bad" == "400" ]] || { echo "a bogus service returned $bad" >&2; exit 1; }
else
  echo "==> skipping the Git smart-HTTP checks (jj or git missing)"
fi

echo "==> stopping heartbeats; the reaper should hand the session back"
deadline=$((SECONDS + timeout_s))
until [[ "$(curl -sS -H "authorization: Bearer $exec_token" \
  "$base_url/api/v1/sessions/$session_id" \
  | json '["executor_device_id"]')" == "None" ]]; do
  if (( SECONDS >= deadline )); then
    echo "the session was never reclaimed" >&2
    exit 1
  fi
  sleep 1
done

echo "==> the fallback warned about the last checkpoint"
curl -sS -H "authorization: Bearer $exec_token" \
  "$base_url/api/v1/sessions/$session_id/events" >"$data_dir/events2.json"
python3 - "$data_dir/events2.json" <<'PY' || exit 1
import json, sys
warnings = [
    event["payload"]["progress"].get("warning")
    for event in json.load(open(sys.argv[1]))["items"]
    if event["payload"].get("type") == "handoff_progress"
]
warnings = [w for w in warnings if w]
assert warnings, "the fallback recorded no warning"
assert any("checkpoint" in w for w in warnings), warnings
PY

echo "==> the retired executor can no longer write"
status=$(curl -sS -o /dev/null -w '%{http_code}' -X POST \
  -H "authorization: Bearer $exec_token" -H 'content-type: application/json' \
  -d '{"role":"assistant","parts":[]}' \
  "$base_url/api/v1/executors/sessions/$session_id/messages")
[[ "$status" == "409" ]] || { echo "the retired executor got $status, expected 409" >&2; exit 1; }

echo "==> handoff e2e passed (project $project_id, session $session_id, executor $exec_device)"
