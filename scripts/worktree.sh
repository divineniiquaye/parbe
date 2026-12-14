#!/usr/bin/env bash
# Task worktrees for SuperHost (AGENTS.md §9, docs/development-plan.md §12).
#   mise run wt:new <type>/<scope>-<slug> [--base <ref>]
#   mise run wt:rm  <branch|path> [--force]
#   mise run wt:ls
set -euo pipefail

usage() {
  cat <<'EOF'
Usage:
  scripts/worktree.sh new <type>/<scope>-<slug> [--base <ref>]
      Validate the branch (types feat|fix|chore|docs|ci|test|refactor|build|perf|style; scopes web|admin|
      ui|brand|validation|api|backend|db|auth|infra|docs|plan|deps|ci), fetch origin, and add
      ../parbe-<scope>-<slug> on a new branch from origin/main. --base <ref> starts from another
      commit instead (stacking, or testing an unmerged branch); the default stays origin/main.
      Then, inside the new worktree: mise trust, mise install, mise run install, mise run setup:hooks,
      mise run cache:doctor. Stops at the first failing step and leaves the worktree for inspection.

  scripts/worktree.sh rm <branch|path> [--force]
      Remove the worktree and its local branch. Refuses on uncommitted changes, and on commits that
      are not on any origin ref, unless --force (which also discards uncommitted work). Only a direct
      child ../parbe-<name> of the main checkout's parent is removed; the main checkout, any other
      path, and a symlink that resolves outside the pattern are refused. Never touches the pnpm store
      or the kache store (kache removes orphaned targets itself).

  scripts/worktree.sh ls
      List the git worktrees.

Environment (local development only):
  Nothing is copied from another checkout. The main checkout's .env.local files hold production
  values (Neon, Vercel OIDC), so `new` never copies them. It writes frontend/apps/admin/.env.local
  and frontend/apps/web/.env.local for the new worktree only: local Postgres on 127.0.0.1:5433, one
  fresh random BETTER_AUTH_SECRET shared by both, a random AUTH_PROXY_TOKEN, a random
  WEB_SERVICE_TOKEN for the web, and localhost origins. BLOB_READ_WRITE_TOKEN is not set, so uploads
  need it added by hand. The Rust API reads only the process environment, and the mise tasks supply
  its local values (including the matching internal token and a local encryption key); the printed
  WEB_SERVICE_TOKEN is the value to export for dev:api so that it matches the web env.
EOF
}

die() {
  printf 'wt: %s\n' "$*" >&2
  exit 1
}

info() {
  printf 'wt: %s\n' "$*"
}

# The main checkout is the parent of the common .git directory, even when run from a linked worktree.
main_root() {
  local common
  common="$(git rev-parse --path-format=absolute --git-common-dir)" || die "not inside a git repository"
  dirname -- "$common"
}

# Prints "<path><TAB><branch-ref-or-empty>" for each worktree. The first entry is the main checkout.
list_worktrees() {
  git -C "$1" worktree list --porcelain | awk '
    /^worktree / { if (p != "") print p "\t" b; p = substr($0, 10); b = "" }
    /^branch /   { b = substr($0, 8) }
    END          { if (p != "") print p "\t" b }
  '
}

# Runs a command inside a worktree. Arguments are passed as data, never through a shell string.
run_in() {
  local dir="$1"
  shift
  if ! (cd -- "$dir" && "$@"); then
    die "failed in $dir: $* (worktree kept; inspect it, then remove with: scripts/worktree.sh rm $dir)"
  fi
}

# Writes the local-only env files. Secrets go into the files; only the WEB_SERVICE_TOKEN value is printed.
write_local_env() {
  local wt="$1" admin="frontend/apps/admin/.env.local" web="frontend/apps/web/.env.local" secret proxy internal web_token file
  secret="$(openssl rand -base64 32 2>/dev/null || true)"
  if [[ -z $secret ]]; then
    secret="$(head -c 32 /dev/urandom | base64)"
  fi
  proxy="$(openssl rand -hex 32 2>/dev/null || true)"
  if [[ -z $proxy ]]; then
    proxy="$(head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n')"
  fi
  web_token="$(openssl rand -hex 32 2>/dev/null || true)"
  if [[ -z $web_token ]]; then
    web_token="$(head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n')"
  fi
  internal="local-internal-service-token-0123456789abcdef"

  (
    umask 077
    cat >"$wt/$admin" <<EOF
# Local admin env file (Postgres on 127.0.0.1:5433). Gitignored; add BLOB_READ_WRITE_TOKEN by hand for uploads.
DATABASE_URL=postgres://postgres:postgres@localhost:5433/superhost
DATABASE_URL_UNPOOLED=postgres://postgres:postgres@localhost:5433/superhost
BETTER_AUTH_SECRET=$secret
BETTER_AUTH_URL=http://localhost:3001
SUPERHOST_API_URL=http://localhost:8080
NEXT_PUBLIC_WEB_URL=http://localhost:3000
APP_ENV=development
WEB_ORIGINS=http://localhost:3000
AUTH_PROXY_TOKEN=$proxy
INTERNAL_SERVICE_TOKEN=$internal
EOF
    cat >"$wt/$web" <<EOF
# Local web env file: the same auth host and secret as admin; no AUTH_COOKIE_DOMAIN locally.
BETTER_AUTH_SECRET=$secret
BETTER_AUTH_URL=http://localhost:3001
DATABASE_URL=postgres://postgres:postgres@localhost:5433/superhost
SUPERHOST_API_URL=http://localhost:8080
# WEB_SERVICE_TOKEN is server-to-server only (`api.md` §21.2): export the printed value before dev:api and dev:web.
WEB_SERVICE_TOKEN=$web_token
WEB_URL=http://localhost:3000
WEB_ORIGINS=http://localhost:3000
AUTH_PROXY_TOKEN=$proxy
APP_ENV=development
NEXT_PUBLIC_ADMIN_URL=http://localhost:3001
EOF
  )
  for file in "$wt/$admin" "$wt/$web"; do
    chmod 600 -- "$file"
    if ! git -C "$wt" check-ignore -q -- "${file#"$wt/"}"; then
      rm -f -- "$file"
      die "${file#"$wt/"} is not gitignored in $wt; refused"
    fi
  done
  info "web env written with a random WEB_SERVICE_TOKEN; export it so the API and the web agree:"
  info "  export WEB_SERVICE_TOKEN=$web_token"
}

cmd_new() {
  local branch="" base="origin/main" re
  while (($#)); do
    case "$1" in
      --base)
        (($# >= 2)) || die "--base needs a ref"
        base="$2"
        shift 2
        ;;
      -h | --help)
        usage
        exit 0
        ;;
      -*) die "unknown option: $1" ;;
      *)
        [[ -z $branch ]] || die "one branch name expected"
        branch="$1"
        shift
        ;;
    esac
  done
  [[ -n $branch ]] || die "usage: scripts/worktree.sh new <type>/<scope>-<slug>"

  re='^(feat|fix|chore|docs|ci|test|refactor|build|perf|style)/(web|admin|ui|brand|validation|api|backend|db|auth|infra|docs|plan|deps|ci)-[a-z0-9]+(-[a-z0-9]+)*$'
  [[ $branch =~ $re ]] || die "branch '$branch' must match <type>/<scope>-<slug>, e.g. feat/admin-owner-reports"
  command -v mise >/dev/null 2>&1 || die "mise is not installed (https://mise.jdx.dev)"

  local root parent path
  root="$(main_root)"
  parent="$(dirname -- "$root")"
  path="$parent/parbe-${branch#*/}"

  info "fetching origin"
  git -C "$root" fetch --quiet origin || die "git fetch origin failed"
  git -C "$root" rev-parse --verify --quiet "$base^{commit}" >/dev/null || die "base '$base' is not a commit"
  if git -C "$root" show-ref --verify --quiet "refs/heads/$branch"; then
    die "local branch $branch already exists"
  fi
  if git -C "$root" show-ref --verify --quiet "refs/remotes/origin/$branch"; then
    die "origin/$branch already exists"
  fi
  [[ ! -e $path ]] || die "path $path already exists"

  info "adding $path on a new branch $branch from $base"
  git -C "$root" worktree add -b "$branch" "$path" "$base"

  info "writing local-only env file frontend/apps/admin/.env.local (local Postgres, no production values)"
  write_local_env "$path"

  info "mise trust, install, deps, hooks, cache check"
  run_in "$path" mise trust
  run_in "$path" mise install
  run_in "$path" mise run install
  run_in "$path" mise run setup:hooks
  run_in "$path" mise run cache:doctor

  info "ready: $path (branch $branch)"
  info "next: cd $path"
}

# Only a direct child ../parbe-<name> of the main checkout's parent may be removed. Both sides are resolved first.
assert_task_worktree() {
  local wt="$1" main="$2" real main_real parent
  real="$(realpath -m -- "$wt")"
  main_real="$(realpath -m -- "$main")"
  parent="$(dirname -- "$main_real")"
  [[ $real != "$main_real" ]] || die "refusing to remove the main checkout ($main)"
  case "$real" in
    "$parent"/parbe-?*/*) die "refusing: $wt is nested below $parent/parbe-*; only a direct child is a task worktree" ;;
    "$parent"/parbe-?*) ;;
    *) die "refusing: $wt is not a task worktree (expected $parent/parbe-<name>)" ;;
  esac
}

cmd_rm() {
  local target="" force=0 root main_path p b wt_path="" wt_branch="" branch=""
  while (($#)); do
    case "$1" in
      --force)
        force=1
        shift
        ;;
      -h | --help)
        usage
        exit 0
        ;;
      -*) die "unknown option: $1" ;;
      *)
        [[ -z $target ]] || die "one branch or path expected"
        target="$1"
        shift
        ;;
    esac
  done
  [[ -n $target ]] || die "usage: scripts/worktree.sh rm <branch|path> [--force]"

  root="$(main_root)"
  main_path=""
  local want_path="" base="${MISE_ORIGINAL_CWD:-$PWD}" abs
  # mise runs tasks from the config root; a relative path means what the caller typed.
  if [[ $target == /* ]]; then abs="$target"; else abs="$base/$target"; fi
  if [[ -e $abs ]]; then
    want_path="$(realpath -- "$abs")"
  fi
  while IFS=$'\t' read -r p b; do
    [[ -n $main_path ]] || main_path="$p"
    if [[ $p == "$want_path" || ${b#refs/heads/} == "$target" ]]; then
      wt_path="$p"
      wt_branch="${b#refs/heads/}"
    fi
  done < <(list_worktrees "$root")

  [[ -n $wt_path ]] || die "no worktree matches '$target'"
  assert_task_worktree "$wt_path" "$main_path"
  branch="$wt_branch"

  if ((!force)); then
    if [[ -n "$(git -C "$wt_path" status --porcelain)" ]]; then
      die "uncommitted changes in $wt_path (commit them, or rerun with --force)"
    fi
    if [[ -n $branch ]]; then
      local unpushed
      unpushed="$(git -C "$root" rev-list --count "$branch" --not --remotes=origin)"
      if ((unpushed > 0)); then
        die "$unpushed commit(s) on $branch are not on origin (push first, or rerun with --force)"
      fi
    fi
  fi

  info "removing worktree $wt_path"
  if ((force)); then
    git -C "$root" worktree remove --force -- "$wt_path"
  else
    git -C "$root" worktree remove -- "$wt_path"
  fi
  # Without --force the checks above proved every commit is on an origin ref, so deleting the local
  # branch with -D loses nothing. That covers a squash-merged branch, which -d would refuse.
  if [[ -n $branch ]]; then
    git -C "$root" branch -D -- "$branch"
  fi
  git -C "$root" worktree prune
  info "removed $wt_path"
}

cmd_ls() {
  git -C "$(main_root)" worktree list
}

main() {
  if (($# == 0)); then
    usage
    exit 1
  fi
  local sub="$1"
  shift
  case "$sub" in
    new) cmd_new "$@" ;;
    rm) cmd_rm "$@" ;;
    ls) cmd_ls "$@" ;;
    -h | --help | help) usage ;;
    *) die "unknown command: $sub (new | rm | ls)" ;;
  esac
}

main "$@"
