#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Cross-machine executor acceptance (spec Phase 9).
#
# The open Phase 9 item asks for a session that starts on the server, moves to
# a desktop client mid-session, and continues there. This script runs the real
# desktop client binary in `--executor` mode with its own data directory — the
# closest stand-in for a second machine available on one host — plus a mock
# model endpoint the executor reaches over HTTP, and asserts:
#
#   1. the client registers as an executor and the switcher lists it;
#   2. the session moves and records the handoff steps;
#   3. the executor clones the project over the API into its own workspace,
#      outside the server's data directory, with the pushed checkpoint in it;
#   4. the answer lands in the same session log the controller reads;
#   5. the executor is not handed the answered session again (the model is
#      called exactly twice: once by the server before the move, once after).
#
# Usage: scripts/cross-machine-e2e.sh
#
# Build commands honour $CARGO so the repository's mbx wrapper can be used
# locally (CARGO=mbx scripts/cross-machine-e2e.sh) while CI keeps plain cargo.
# jj (0.34) must be on PATH or in .tools/; it is the VCS the executor clones
# with.

set -Eeuo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

# mbx resolves its own cargo from $CARGO, so forwarding "mbx" would make it
# invoke itself. Keep the wrapper in a private variable instead.
cargo_cmd="${CARGO:-cargo}"
unset CARGO
base_url="${SMUTJE_CROSS_MACHINE_URL:-http://127.0.0.1:18091}"
port="${base_url##*:}"
db_port="${SMUTJE_DB_PORT:-55443}"
mock_auth_port="${MOCK_AUTH_PORT:-19004}"
mock_llm_port="${MOCK_LLM_PORT:-19005}"
mock_auth_url="http://127.0.0.1:${mock_auth_port}"
mock_llm_url="http://127.0.0.1:${mock_llm_port}"
timeout_s="${SMUTJE_E2E_TIMEOUT:-240}"
executor_timeout="${SMUTJE_EXECUTOR_TIMEOUT:-6}"
llm_reply="Cross-machine reply #{call}."
data_dir="$(mktemp -d -t smutje-cross-machine-e2e.XXXXXX)"
exec_home="$(mktemp -d -t smutje-executor.XXXXXX)"
db_container="smutje-cross-machine-e2e-db-$$"
server_pid=""
mock_auth_pid=""
mock_llm_pid=""
client_pid=""

# jj needs an identity before it will create or push a change; every jj process
# here — server, executor, and the test's own checks — inherits this file.
export JJ_CONFIG="$data_dir/jjconfig.toml"
cat >"$JJ_CONFIG" <<'EOF'
[user]
name = "Smutje E2E"
email = "smutje@example.invalid"
EOF

# jj is the VCS the executor clones with; the repository keeps it in .tools/.
if ! command -v jj >/dev/null 2>&1 && [[ -x "$repo_root/.tools/jj" ]]; then
  PATH="$repo_root/.tools:$PATH"
  export PATH
fi
if ! command -v jj >/dev/null 2>&1; then
  echo "jj (0.34) is required on PATH or in .tools/ — see docs/state.md" >&2
  exit 1
fi

runtime="docker"
command -v docker >/dev/null 2>&1 || runtime="podman"

cleanup() {
  local status=$?
  trap - EXIT INT TERM
  [[ -n "$client_pid" ]] && { kill "$client_pid" 2>/dev/null || true; wait "$client_pid" 2>/dev/null || true; }
  [[ -n "$server_pid" ]] && { kill "$server_pid" 2>/dev/null || true; wait "$server_pid" 2>/dev/null || true; }
  [[ -n "$mock_llm_pid" ]] && { kill "$mock_llm_pid" 2>/dev/null || true; wait "$mock_llm_pid" 2>/dev/null || true; }
  [[ -n "$mock_auth_pid" ]] && { kill "$mock_auth_pid" 2>/dev/null || true; wait "$mock_auth_pid" 2>/dev/null || true; }
  "$runtime" rm -f "$db_container" >/dev/null 2>&1 || true
  if [[ $status -ne 0 ]]; then
    echo "==> cross-machine e2e failed (exit $status)" >&2
    echo "--- server log ---" >&2
    tail -40 "$data_dir/server.log" >&2 || true
    echo "--- executor log ---" >&2
    tail -40 "$exec_home/client.log" >&2 || true
  fi
  rm -rf "$data_dir" "$exec_home"
  exit "$status"
}
trap cleanup EXIT INT TERM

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

# Waits until a session has an assistant message containing $2.
wait_for_answer() {
  local session="$1" needle="$2" token="$3" deadline=$((SECONDS + timeout_s))
  while :; do
    curl -sS -H "authorization: Bearer $token" \
      "$base_url/api/v1/sessions/$session/messages" >"$data_dir/messages.json"
    if python3 - "$data_dir/messages.json" "$needle" <<'PY'
import json, sys
items = json.load(open(sys.argv[1]))["items"]
needle = sys.argv[2]
for message in items:
    if message["role"] != "assistant":
        continue
    text = "".join(part.get("text", "") for part in message["parts"] if part.get("type") == "text")
    if needle in text:
        raise SystemExit(0)
raise SystemExit(1)
PY
    then
      return 0
    fi
    if (( SECONDS >= deadline )); then
      echo "timed out waiting for an answer containing \"$needle\"" >&2
      return 1
    fi
    sleep 1
  done
}

cat >"$data_dir/auth.toml" <<EOF
[oidc.mock]
id = "mock"
name = "Mock OIDC"
issuer = "$mock_auth_url/oidc"
client_id = "smutje"
client_secret = "secret"
redirect_uri = "$base_url/api/v1/auth/callback/oidc/mock"
scopes = ["openid", "profile", "email"]
allow_http = true
kind = "oidc"
EOF

echo "==> building the mock servers, the server, and the desktop client"
"$cargo_cmd" build -q -p smutje-mock-auth -p smutje-mock-llm -p smutje-server -p smutje-client
bin_dir="${CARGO_TARGET_DIR:-$repo_root/target}/debug"

echo "==> starting the mock authorization server on $mock_auth_url"
MOCK_AUTH_BIND="127.0.0.1:${mock_auth_port}" \
MOCK_AUTH_PUBLIC_URL="$mock_auth_url" \
RUST_LOG="${RUST_LOG:-warn}" \
  "$bin_dir/smutje-mock-auth" >"$data_dir/mock-auth.log" 2>&1 &
mock_auth_pid=$!

echo "==> starting the mock model endpoint on $mock_llm_url"
MOCK_LLM_BIND="127.0.0.1:${mock_llm_port}" \
MOCK_LLM_MODEL="mock-model" \
MOCK_LLM_REPLY="$llm_reply" \
RUST_LOG="${RUST_LOG:-warn}" \
  "$bin_dir/smutje-mock-llm" >"$data_dir/mock-llm.log" 2>&1 &
mock_llm_pid=$!

wait_for "$mock_auth_url/oidc/.well-known/openid-configuration" "mock OIDC discovery"
wait_for "$mock_llm_url/healthz" "mock model endpoint"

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
SMUTJE_DEV_TOKEN="dev-token" \
SMUTJE_SYNC=1 \
SMUTJE_MODEL="ollama/mock-model" \
SMUTJE_OLLAMA_BASE_URL="$mock_llm_url/v1" \
SMUTJE_EXECUTOR_TIMEOUT="$executor_timeout" \
SMUTJE_EXECUTOR_FALLBACK=1 \
SMUTJE_AUTH_CONFIG="$data_dir/auth.toml" \
SMUTJE_PUBLIC_URL="$base_url" \
SMUTJE_DATA_DIR="$data_dir" \
RUST_LOG="${RUST_LOG:-smutje_server=info}" \
RUST_BACKTRACE=0 \
  "$bin_dir/smutje-server" >"$data_dir/server.log" 2>&1 &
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

echo "==> signing in as the controller and as the desktop device"
read -r controller_token _ <<<"$(login browser linux)"
read -r desktop_token desktop_device <<<"$(login desktop macos)"
echo "    desktop device $desktop_device"

echo "==> the executor's provider key reaches it as a stored credential"
curl -sS -o /dev/null -X PUT -H "authorization: Bearer $controller_token" \
  -H 'content-type: application/json' \
  -d "{\"base_url\":\"$mock_llm_url/v1\"}" \
  "$base_url/api/v1/providers/ollama/credentials"

echo "==> starting the desktop client in --executor mode (workspace $exec_home)"
SMUTJE_SERVER="$base_url" \
SMUTJE_TOKEN="$desktop_token" \
SMUTJE_DATA_DIR="$exec_home" \
SMUTJE_EXECUTOR_MAX_SESSIONS=1 \
RUST_LOG="${RUST_LOG:-warn}" \
  "$bin_dir/smutje-client" --executor >"$exec_home/client.log" 2>&1 &
client_pid=$!

deadline=$((SECONDS + timeout_s))
until grep -q "registered" "$exec_home/client.log" 2>/dev/null; do
  if ! kill -0 "$client_pid" 2>/dev/null; then
    echo "the client executor exited before registering:" >&2
    cat "$exec_home/client.log" >&2
    exit 1
  fi
  if (( SECONDS >= deadline )); then
    echo "the client executor never registered" >&2
    cat "$exec_home/client.log" >&2
    exit 1
  fi
  sleep 1
done

echo "==> the switcher lists the desktop client as an executor"
curl -sS -H "authorization: Bearer $controller_token" \
  "$base_url/api/v1/executors" >"$data_dir/listing.json"
python3 - "$desktop_device" "$data_dir/listing.json" <<'PY' || exit 1
import json, sys
device, path = sys.argv[1], sys.argv[2]
items = json.load(open(path))["items"]
mine = [item for item in items if item.get("device_id") == device]
assert mine, f"the desktop device {device} is missing from the listing"
assert mine[0]["state"] == "online", f"the desktop device is {mine[0]['state']}"
assert mine[0]["capabilities"]["can_execute"] is True
PY

echo "==> creating a project and a session that starts on the server"
project_id=$(curl -sS -X POST -H "authorization: Bearer $controller_token" \
  -H 'content-type: application/json' -d '{"name":"cross-machine"}' \
  "$base_url/api/v1/projects" | json '["id"]')
session_id=$(curl -sS -X POST -H "authorization: Bearer $controller_token" \
  -H 'content-type: application/json' \
  -d "{\"project_id\":\"$project_id\",\"title\":\"move me\",\"model\":\"ollama/mock-model\"}" \
  "$base_url/api/v1/sessions" | json '["id"]')

# Something for the checkpoint to carry: the executor can only see it if the
# server pushed it and the clone fetched it over HTTP.
printf 'hello from the server machine\n' >"$data_dir/projects/$project_id/hello.txt"

echo "==> the server answers the first message"
curl -sS -o /dev/null -X POST -H "authorization: Bearer $controller_token" \
  -H 'content-type: application/json' \
  -d '{"text":"Start on the server, then move to the desktop."}' \
  "$base_url/api/v1/sessions/$session_id/messages"
wait_for_answer "$session_id" "Cross-machine reply #1" "$controller_token"

echo "==> moving the session to the desktop and continuing there"
moved=$(curl -sS -X POST -H "authorization: Bearer $controller_token" \
  -H 'content-type: application/json' \
  -d "{\"target\":{\"kind\":\"device\",\"device_id\":\"$desktop_device\"}}" \
  "$base_url/api/v1/sessions/$session_id/executor")
[[ "$(printf '%s' "$moved" | json '["executor_device_id"]')" == "$desktop_device" ]] || {
  echo "the session did not move to the desktop" >&2; exit 1; }
curl -sS -o /dev/null -X POST -H "authorization: Bearer $controller_token" \
  -H 'content-type: application/json' \
  -d '{"text":"Continue on the desktop."}' \
  "$base_url/api/v1/sessions/$session_id/messages"
wait_for_answer "$session_id" "Cross-machine reply #2" "$controller_token"

echo "==> the executor cloned the project over the API, outside the server data dir"
exec_ws="$exec_home/executor/$project_id"
[[ -d "$exec_ws/.jj" ]] || { echo "no working copy at $exec_ws" >&2; exit 1; }
case "$exec_ws" in
  "$data_dir"/*) echo "the executor workspace is inside the server data dir" >&2; exit 1 ;;
esac
[[ -f "$exec_ws/hello.txt" ]] || { echo "the cloned workspace is missing hello.txt" >&2; exit 1; }
grep -q "hello from the server machine" "$exec_ws/hello.txt" || {
  echo "the cloned hello.txt has the wrong contents" >&2; exit 1; }
grep -rq "$desktop_token" "$exec_ws/.jj" && {
  echo "the access token leaked into the executor's workspace metadata" >&2; exit 1; }

echo "==> the answer is in the controller's event log"
curl -sS -H "authorization: Bearer $controller_token" \
  "$base_url/api/v1/sessions/$session_id/events" >"$data_dir/events.json"
grep -q "Cross-machine reply #2" "$data_dir/events.json" || {
  echo "the executor's answer never reached the event log" >&2; exit 1; }
python3 - "$data_dir/events.json" <<'PY' || exit 1
import json, sys
want = ["pausing", "pushing", "pulling", "starting"]
steps = []
for event in json.load(open(sys.argv[1]))["items"]:
    payload = event["payload"]
    if payload.get("type") != "handoff_progress":
        continue
    progress = payload["progress"]
    if progress["state"] == "running":
        steps.append(progress["step"])
assert steps == want, f"handoff steps {steps} != {want}"
PY

# Three heartbeat intervals: if the executor were handed the answered session
# again, the mock model would see another call and another reply. Two calls is
# the expected total — one from the server before the move, one from the
# desktop after it.
echo "==> the answered session is not handed out again"
sleep $(( executor_timeout + 2 ))
calls=$(grep -c "completion #" "$data_dir/mock-llm.log" || true)
[[ "$calls" == "2" ]] || { echo "the model was called $calls times, expected 2" >&2; exit 1; }
curl -sS -H "authorization: Bearer $controller_token" \
  "$base_url/api/v1/sessions/$session_id/messages" >"$data_dir/final-messages.json"
python3 - "$data_dir/final-messages.json" <<'PY' || exit 1
import json, sys
items = json.load(open(sys.argv[1]))["items"]
answers = [
    "".join(part.get("text", "") for part in message["parts"] if part.get("type") == "text")
    for message in items
    if message["role"] == "assistant"
]
assert len(answers) == 2, f"expected the server's answer and one from the executor, got {answers}"
assert "Cross-machine reply #1" in answers[0], answers
assert "Cross-machine reply #2" in answers[1], answers
PY

echo "==> cross-machine e2e passed (project $project_id, session $session_id, executor $desktop_device)"
