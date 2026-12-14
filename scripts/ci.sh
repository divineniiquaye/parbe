#!/usr/bin/env bash
# CI runner: the mise tasks each CI job runs. A group is one task of one language: js-check, js-test, js-build,
# rust-check, rust-test or rust-build. .github/workflows/frontend.yml and backend.yml call it once per task.
# Usage: scripts/ci.sh [dir] [GROUP]. dir defaults to this checkout; GROUP defaults to all six.
# One PASS, FAIL, SKIP or INFO line per step, then SUMMARY (and FAILED on failure). Exit 0 when no step FAILs,
# 1 otherwise, 2 for bad arguments. A project dir with no manifest FAILs; an absent one SKIPs.
# Every step is a mise task: this script never calls pnpm or cargo itself.
set -u

usage() {
  echo "usage: scripts/ci.sh [dir] [js-check|js-test|js-build|rust-check|rust-test|rust-build|all]" >&2
}

if [ "$#" -gt 2 ]; then
  usage
  exit 2
fi

which="${2:-all}"
case "$which" in
  js-check | js-test | js-build | rust-check | rust-test | rust-build | all) ;;
  *)
    echo "scripts/ci.sh: unknown group '$which' (use one of: js-check js-test js-build rust-check rust-test rust-build all)" >&2
    usage
    exit 2
    ;;
esac

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
if [ -n "${1:-}" ]; then
  dir="$(cd -- "$1" 2>/dev/null && pwd)" || {
    echo "FAIL  project   (not a directory: $1)"
    echo "SUMMARY pass=0 fail=1 skip=0"
    echo "FAILED: project"
    exit 1
  }
else
  dir="$root"
fi

scratch="${TMPDIR:-${HOME:-.}/.cache}/superhost-ci"
mkdir -p -- "$scratch" || {
  echo "FAIL  scratch   (cannot create $scratch)"
  exit 1
}
log_dir="$(mktemp -d "$scratch/logs.XXXXXX")" || {
  echo "FAIL  scratch   (mktemp failed in $scratch)"
  exit 1
}

pass=0
fail=0
skip=0
info=0
failed_steps=()

# Lines of a failed step's log that a local run prints. GitHub Actions prints the whole log.
LOG_TAIL=60

# show_log NAME LOG OUTCOME: prints a step's log. In GitHub Actions a PASS or INFO log is folded
# into a group, and a FAIL log is printed in full, so the job log shows the failure. Elsewhere only
# a FAIL prints anything: the last $LOG_TAIL lines of its log.
show_log() {
  local name="$1" log="$2" outcome="$3"
  if [ "${GITHUB_ACTIONS:-}" = "true" ]; then
    if [ "$outcome" = "FAIL" ]; then
      echo "----- full log: $name"
      cat -- "$log"
      echo "----- end of log: $name"
    else
      echo "::group::$outcome $name"
      cat -- "$log"
      echo "::endgroup::"
    fi
  elif [ "$outcome" = "FAIL" ]; then
    echo "----- last $LOG_TAIL lines of the log: $name"
    tail -n "$LOG_TAIL" -- "$log"
    echo "-----"
  fi
}

# Runs a command inside a directory. The directory and the command are separate arguments.
run_in() {
  local d="$1"
  shift
  (cd -- "$d" && "$@")
}

# step NAME COMMAND...: a gate. Its output goes to the log; the exit status decides PASS or FAIL.
step() {
  local name="$1"
  shift
  local log="$log_dir/${name// /_}.log" rc=0
  "$@" >"$log" 2>&1 || rc=$?
  if [ "$rc" -eq 0 ]; then
    echo "PASS  $name"
    pass=$((pass + 1))
    show_log "$name" "$log" PASS
  else
    echo "FAIL  $name   (exit $rc; log: $log)"
    fail=$((fail + 1))
    failed_steps+=("$name")
    show_log "$name" "$log" FAIL
  fi
}

# info_step NAME COMMAND...: reports the result but never fails the run.
info_step() {
  local name="$1"
  shift
  local log="$log_dir/${name// /_}.log" rc=0
  "$@" >"$log" 2>&1 || rc=$?
  echo "INFO  $name   (informational, exit $rc; does not fail the run; log: $log)"
  info=$((info + 1))
  show_log "$name" "$log" INFO
}

skip_step() {
  echo "SKIP  $1   ($2)"
  skip=$((skip + 1))
}

fail_now() {
  echo "FAIL  $1   ($2)"
  fail=$((fail + 1))
  failed_steps+=("$1")
}

finish() {
  echo "SUMMARY pass=$pass fail=$fail skip=$skip"
  if [ "$fail" -gt 0 ]; then
    local joined="" name
    for name in "${failed_steps[@]}"; do
      joined="${joined:+$joined, }$name"
    done
    echo "FAILED: $joined"
  fi
  echo "logs: $log_dir"
  [ "$fail" -eq 0 ]
}

# Checks the mise prerequisites once, before any step. Each failure says what to do.
mise_ready() {
  if ! command -v mise >/dev/null 2>&1; then
    fail_now "mise" "mise is not installed (https://mise.jdx.dev); nothing was checked"
    return 1
  fi
  if [ ! -f "$dir/mise.toml" ]; then
    fail_now "mise.toml" "$dir has no mise.toml; mise is the entry point for every step"
    return 1
  fi
  if mise -C "$dir" trust --show 2>/dev/null | grep -q ': untrusted$'; then
    fail_now "mise trust" "$dir/mise.toml is not trusted; run: mise trust in $dir"
    return 1
  fi
  return 0
}

# js_ready and rust_ready check the project directories a group needs. A missing directory SKIPs the
# group; a broken one FAILs it. Each returns 1 when the group must not run.
js_ready() {
  local fe="$dir/frontend"
  if [ ! -d "$fe" ]; then
    skip_step "js" "no frontend/ directory"
    return 1
  fi
  if [ ! -f "$fe/package.json" ]; then
    fail_now "js manifest" "frontend/ exists but frontend/package.json is missing"
    return 1
  fi
  return 0
}

rust_ready() {
  local be="$dir/backend"
  if [ ! -d "$be" ]; then
    skip_step "rust" "no backend/ directory"
    return 1
  fi
  if [ ! -f "$be/Cargo.toml" ]; then
    fail_now "rust manifest" "backend/ exists but backend/Cargo.toml is missing"
    return 1
  fi
  return 0
}

# Each JS group installs the locked dependencies first, so every parallel job stands alone.
run_js_check() {
  js_ready || return 0
  step "js install" run_in "$dir" mise run install
  step "js check:frontend" run_in "$dir" mise run check:frontend
}

run_js_test() {
  js_ready || return 0
  step "js install" run_in "$dir" mise run install
  step "js test:frontend" run_in "$dir" mise run test:frontend
}

run_js_build() {
  js_ready || return 0
  step "js install" run_in "$dir" mise run install
  step "js build:frontend" run_in "$dir" mise run build:frontend
}

run_rust_check() {
  rust_ready || return 0
  step "rust check:backend" run_in "$dir" mise run check:backend
}

run_rust_test() {
  rust_ready || return 0
  # #[sqlx::test] fails (never skips) when the database is unreachable; test:backend reads DATABASE_URL (CI sets it).
  step "rust test:backend" run_in "$dir" mise run test:backend
  info_step "rust cache:doctor" run_in "$dir" mise run cache:doctor
  info_step "rust cache:stats" run_in "$dir" mise run cache:stats
}

run_rust_build() {
  rust_ready || return 0
  step "rust build:backend" run_in "$dir" mise run build:backend
}

if [ ! -d "$dir/frontend" ] && [ ! -d "$dir/backend" ]; then
  fail_now "project" "neither frontend/ nor backend/ exists in $dir"
  finish
  exit 1
fi

if mise_ready; then
  case "$which" in
    js-check) run_js_check ;;
    js-test) run_js_test ;;
    js-build) run_js_build ;;
    rust-check) run_rust_check ;;
    rust-test) run_rust_test ;;
    rust-build) run_rust_build ;;
    all)
      run_js_check
      run_js_test
      run_js_build
      run_rust_check
      run_rust_test
      run_rust_build
      ;;
  esac
fi

finish
