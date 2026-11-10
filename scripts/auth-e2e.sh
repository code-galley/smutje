#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Authentication acceptance test against the local mock OIDC + AT Protocol
# authorization server:
#   1. OIDC login (web), create a project.
#   2. AT Protocol login (desktop) as a separate account.
#   3. Link the AT identity to the OIDC account (merges the empty account).
#   4. Verify both identities see the same project.
#   5. Refresh-token rotation, device revocation, and logout.
#
# Usage: scripts/auth-e2e.sh

set -Eeuo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

base_url="${SMUTJE_AUTH_URL:-http://127.0.0.1:18088}"
port="${base_url##*:}"
db_port="${SMUTJE_DB_PORT:-55440}"
mock_port="${MOCK_AUTH_PORT:-19000}"
mock_url="http://127.0.0.1:${mock_port}"
timeout_s="${SMUTJE_E2E_TIMEOUT:-180}"
data_dir="$(mktemp -d -t smutje-auth-e2e.XXXXXX)"
db_container="smutje-auth-e2e-db-$$"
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
  rm -rf "$data_dir"
  [[ $status -ne 0 ]] && echo "==> auth e2e failed (exit $status)" >&2
  exit "$status"
}
trap cleanup EXIT INT TERM

json() { python3 -c "import json,sys; v=json.load(sys.stdin); print(v$1)"; }
jsonlen() { python3 -c "import json,sys; print(len(json.load(sys.stdin)$1))"; }

cat >"$data_dir/auth.toml" <<EOF
[atproto]
client_id = "$base_url/oauth/client-metadata.json"
redirect_uri = "$base_url/api/v1/auth/callback/atproto"
allow_http = true
handle_resolver_url = "$mock_url/handle/{handle}"
did_resolver_url = "$mock_url/did/{did}"
authorization_server_url = "$mock_url/at"
pds_url = "$mock_url/pds"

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

echo "==> building mock auth, server, and devcli"
cargo build -q -p smutje-mock-auth -p smutje-server -p smutje-devcli

echo "==> starting the mock authorization server on $mock_url"
MOCK_AUTH_BIND="127.0.0.1:${mock_port}" \
MOCK_AUTH_PUBLIC_URL="$mock_url" \
RUST_LOG="${RUST_LOG:-warn}" \
  cargo run -q -p smutje-mock-auth >"$data_dir/mock-auth.log" 2>&1 &
mock_pid=$!

wait_for() {
  local url="$1" what="$2" deadline=$((SECONDS + timeout_s))
  until curl -fsS "$url" >/dev/null 2>&1; do
    if (( SECONDS >= deadline )); then
      echo "timed out after ${timeout_s}s waiting for $what ($url)" >&2
      tail -50 "$data_dir/mock-auth.log" >&2 || true
      tail -50 "$data_dir/server.log" >&2 || true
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

echo "==> starting the server on $base_url"
DATABASE_URL="postgres://smutje:smutje@127.0.0.1:${db_port}/smutje" \
SMUTJE_LISTEN="127.0.0.1:${port}" \
SMUTJE_DEV_TOKEN="dev-token" \
SMUTJE_SYNC=0 \
SMUTJE_AUTH_CONFIG="$data_dir/auth.toml" \
SMUTJE_PUBLIC_URL="$base_url" \
SMUTJE_DATA_DIR="$data_dir" \
RUST_LOG="${RUST_LOG:-smutje_server=info}" \
  cargo run -q -p smutje-server >"$data_dir/server.log" 2>&1 &
server_pid=$!

echo "==> waiting for readiness"
wait_for "$base_url/healthz" "liveness"
wait_for "$base_url/readyz" "readiness"

echo "==> OIDC login"
start=$(curl -sS -X POST -H 'content-type: application/json' \
  -d "{\"device\":{\"name\":\"web\",\"platform\":\"web\"},\"app_redirect\":\"$base_url/\"}" \
  "$base_url/api/v1/auth/oidc/mock/start")
oidc_url=$(printf '%s' "$start" | json '["authorization_url"]')
oidc_callback=$(curl -sS -o /dev/null -w '%{redirect_url}' "$oidc_url")
app_redirect=$(curl -sS -o /dev/null -w '%{redirect_url}' "$oidc_callback")
login_code=$(python3 -c "import sys,urllib.parse; print(urllib.parse.parse_qs(urllib.parse.urlparse(sys.argv[1]).query)['login_code'][0])" "$app_redirect")
session_a=$(curl -sS -X POST -H 'content-type: application/json' \
  -d "{\"code\":\"$login_code\"}" "$base_url/api/v1/auth/exchange")
user_a=$(printf '%s' "$session_a" | json '["user"]["id"]')
access_a=$(printf '%s' "$session_a" | json '["access_token"]')
refresh_a=$(printf '%s' "$session_a" | json '["refresh_token"]')
device_a=$(printf '%s' "$session_a" | json '["device"]["id"]')
echo "    OIDC user $user_a"

echo "==> creating a project as the OIDC user"
project=$(curl -sS -X POST -H "authorization: Bearer $access_a" \
  -H 'content-type: application/json' \
  -d '{"name":"shared-project"}' "$base_url/api/v1/projects")
project_id=$(printf '%s' "$project" | json '["id"]')

echo "==> AT Protocol login (separate account)"
at_start=$(curl -sS -X POST -H 'content-type: application/json' \
  -d '{"handle":"alice.test","device":{"name":"desktop","platform":"macos"}}' \
  "$base_url/api/v1/auth/atproto/start")
at_url=$(printf '%s' "$at_start" | json '["authorization_url"]')
at_redirect=$(curl -sS -o /dev/null -w '%{redirect_url}' "$at_url")
session_b=$(curl -sS "$at_redirect")
user_b=$(printf '%s' "$session_b" | json '["user"]["id"]')
echo "    AT Proto user $user_b"
[[ "$user_b" != "$user_a" ]] || { echo "expected two separate accounts before linking" >&2; exit 1; }

echo "==> linking the AT identity to the OIDC account"
link_start=$(curl -sS -X POST -H "authorization: Bearer $access_a" \
  -H 'content-type: application/json' \
  -d '{"handle":"alice.test","device":{"name":"desktop-link","platform":"unknown"}}' \
  "$base_url/api/v1/auth/link/atproto/start")
if ! link_url=$(printf '%s' "$link_start" | json '["authorization_url"]' 2>/dev/null); then
  echo "link start failed: $link_start" >&2
  exit 1
fi
link_redirect=$(curl -sS -o /dev/null -w '%{redirect_url}' "$link_url")
session_link=$(curl -sS "$link_redirect")
linked_user=$(printf '%s' "$session_link" | json '["user"]["id"]')
access_link=$(printf '%s' "$session_link" | json '["access_token"]')
device_link=$(printf '%s' "$session_link" | json '["device"]["id"]')
identities=$(printf '%s' "$session_link" | jsonlen '["identities"]')
[[ "$linked_user" == "$user_a" ]] || { echo "link returned user $linked_user, expected $user_a" >&2; exit 1; }
[[ "$identities" == "2" ]] || { echo "expected 2 identities, got $identities" >&2; exit 1; }

echo "==> verifying /auth/me and project visibility"
me=$(curl -sS -H "authorization: Bearer $access_a" "$base_url/api/v1/auth/me")
me_identities=$(printf '%s' "$me" | jsonlen '["identities"]')
me_devices=$(printf '%s' "$me" | jsonlen '["devices"]')
[[ "$me_identities" == "2" ]] || { echo "me identities: $me_identities" >&2; exit 1; }
[[ "$me_devices" -ge 2 ]] || { echo "me devices: $me_devices" >&2; exit 1; }
projects=$(curl -sS -H "authorization: Bearer $access_link" "$base_url/api/v1/projects")
project_count=$(printf '%s' "$projects" | jsonlen '["items"]')
[[ "$project_count" == "1" ]] || { echo "linked account sees $project_count projects" >&2; exit 1; }

echo "==> refresh-token rotation"
refreshed=$(curl -sS -X POST -H 'content-type: application/json' \
  -d "{\"refresh_token\":\"$refresh_a\"}" "$base_url/api/v1/auth/refresh")
new_access=$(printf '%s' "$refreshed" | json '["access_token"]')
new_refresh=$(printf '%s' "$refreshed" | json '["refresh_token"]')
[[ "$new_refresh" != "$refresh_a" ]] || { echo "refresh token was not rotated" >&2; exit 1; }
old_status=$(curl -sS -o /dev/null -w '%{http_code}' -X POST -H 'content-type: application/json' \
  -d "{\"refresh_token\":\"$refresh_a\"}" "$base_url/api/v1/auth/refresh")
[[ "$old_status" == "400" || "$old_status" == "401" ]] || { echo "old refresh token returned $old_status" >&2; exit 1; }

echo "==> device revocation invalidates its tokens"
curl -sS -o /dev/null -X DELETE -H "authorization: Bearer $new_access" \
  "$base_url/api/v1/devices/$device_link"
revoked_status=$(curl -sS -o /dev/null -w '%{http_code}' \
  -H "authorization: Bearer $access_link" "$base_url/api/v1/auth/me")
[[ "$revoked_status" == "401" ]] || { echo "revoked device token returned $revoked_status" >&2; exit 1; }

echo "==> logout invalidates the access token"
curl -sS -o /dev/null -X POST -H "authorization: Bearer $new_access" \
  "$base_url/api/v1/auth/logout"
logout_status=$(curl -sS -o /dev/null -w '%{http_code}' \
  -H "authorization: Bearer $new_access" "$base_url/api/v1/auth/me")
[[ "$logout_status" == "401" ]] || { echo "logged-out token returned $logout_status" >&2; exit 1; }

echo "==> auth e2e passed (user $user_a, project $project_id, devices $device_a/$device_link)"
