#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# End-to-end test: build and start the compose deployment, wait for the
# server to become healthy, then drive it with the dev CLI.
#
# Usage (from anywhere):
#   scripts/e2e.sh
#
# Environment:
#   SMUTJE_DEV_TOKEN     bearer token for the dev CLI (default from .env)
#   SMUTJE_E2E_URL       base URL (default http://127.0.0.1:8080)
#   SMUTJE_E2E_TIMEOUT   seconds to wait for health/readiness (default 180)
#
# If .env does not exist, a throwaway one is created from .env.example.

set -Eeuo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

compose_file="deploy/docker-compose.yml"
env_file=".env"
base_url="${SMUTJE_E2E_URL:-http://127.0.0.1:8080}"
timeout_s="${SMUTJE_E2E_TIMEOUT:-180}"

if [[ ! -f "$env_file" ]]; then
  cp .env.example "$env_file"
  echo "==> created $env_file from .env.example (development defaults)"
fi

# Load the same values the compose file interpolates so the dev CLI gets the
# matching token.
set -a
# shellcheck disable=SC1090
source "$env_file"
set +a

smutje_dev_token="${SMUTJE_DEV_TOKEN:-dev-token}"

compose=(docker compose --env-file "$env_file" -f "$compose_file")

down() {
  "${compose[@]}" down -v --remove-orphans
}

cleanup() {
  local status=$?
  trap - EXIT INT TERM
  if [[ $status -ne 0 ]]; then
    echo "==> e2e failed (exit $status); server logs follow" >&2
    "${compose[@]}" logs --no-color --tail=200 >&2 || true
  fi
  echo "==> stopping compose stack"
  down || true
  exit "$status"
}
trap cleanup EXIT INT TERM

echo "==> building and starting the compose stack"
"${compose[@]}" up -d --build

wait_for() {
  local url="$1" what="$2"
  local deadline=$((SECONDS + timeout_s))
  until curl -fsS "$url" >/dev/null 2>&1; do
    if (( SECONDS >= deadline )); then
      echo "timed out after ${timeout_s}s waiting for $what ($url)" >&2
      return 1
    fi
    sleep 2
  done
}

echo "==> waiting for liveness at $base_url/healthz"
wait_for "$base_url/healthz" "liveness"

echo "==> waiting for readiness at $base_url/readyz"
wait_for "$base_url/readyz" "readiness"

echo "==> running dev CLI e2e"
cargo run --quiet -p smutje-devcli -- e2e \
  --url "$base_url" \
  --token "$smutje_dev_token"

echo "==> e2e passed"
