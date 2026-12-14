#!/usr/bin/env bash
# Guards for mise tasks. Run each guard as the first command of its own task, never through `depends`:
# `mise run --skip-deps` and MISE_TASK_SKIP_DEPENDS=1 skip depends, so a guard there could be bypassed.
#   scripts/guard.sh orchestrator   refuse unless SUPERHOST_ORCHESTRATOR=1 (deploy:*, migrate:production)
#   scripts/guard.sh local-db       refuse unless DATABASE_URL and DATABASE_URL_UNPOOLED are loopback URLs
set -euo pipefail

refuse() {
  printf 'refused: %s\n' "$*" >&2
  exit 1
}

# Loopback check: postgres:// or postgresql:// URLs whose host is exactly localhost, 127.0.0.1 or [::1].
# No query, fragment, backslash or whitespace (a query can carry `host=`, which sqlx honours).
is_loopback_url() {
  local url="$1" rest auth hostport host
  case "$url" in
    postgres://* | postgresql://*) ;;
    *) return 1 ;;
  esac
  case "$url" in
    *'?'* | *'#'* | *\\* | *[[:space:]]*) return 1 ;;
  esac
  rest="${url#*://}"
  auth="${rest%%/*}"
  hostport="${auth##*@}"
  if [[ $hostport == \[* ]]; then
    host="${hostport%%]*}]"
  else
    host="${hostport%%:*}"
  fi
  [[ $host == localhost || $host == 127.0.0.1 || $host == '[::1]' ]]
}

case "${1:-}" in
  orchestrator)
    [[ ${SUPERHOST_ORCHESTRATOR:-} == 1 ]] ||
      refuse "ORCHESTRATOR ONLY (L5). Agents never run deploy or production migrations."
    ;;
  local-db)
    for url in "${DATABASE_URL:-}" "${DATABASE_URL_UNPOOLED:-}"; do
      is_loopback_url "$url" ||
        refuse "local tasks run only against a loopback Postgres (postgres://user:pass@localhost, 127.0.0.1 or [::1], port, database; no query string). Unset the remote DATABASE_URL."
    done
    ;;
  *)
    refuse "unknown guard '${1:-}' (use orchestrator or local-db)"
    ;;
esac
