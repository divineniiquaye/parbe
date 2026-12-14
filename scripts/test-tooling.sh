#!/usr/bin/env bash
# Regression checks for the mise guards, worktree removal, the pre-push guard and the merge gate.
# Usage: scripts/test-tooling.sh (or mise run test:tooling); exit 0 means every check passed.
# Stubs for vercel, gh and git fetch come first on PATH, so nothing deploys, merges or reaches the network.
set -uo pipefail

command -v mise >/dev/null 2>&1 || {
  echo "test-tooling: mise is required" >&2
  exit 1
}
root="$(git rev-parse --show-toplevel)" || exit 1
main="$(dirname -- "$(git rev-parse --path-format=absolute --git-common-dir)")"
parent="$(dirname -- "$main")"
frontend="$(realpath -- "$root/frontend")"
work="$(mktemp -d "${TMPDIR:-/tmp}/superhost-tooling.XXXXXX")" || exit 1
stub="$work/bin"
log="$work/vercel.log"
created_wts=()
created_branches=()
created_links=()
pass=0
fail=0

cleanup() {
  local p
  for p in "${created_links[@]}"; do rm -f -- "$p"; done
  for p in "${created_wts[@]}"; do git -C "$main" worktree remove --force -- "$p" >/dev/null 2>&1; done
  git -C "$main" worktree prune >/dev/null 2>&1
  for p in "${created_branches[@]}"; do git -C "$main" branch -D -- "$p" >/dev/null 2>&1; done
  rm -rf -- "$work"
}
trap cleanup EXIT

ok() {
  pass=$((pass + 1))
  printf 'ok    %s\n' "$1"
}
bad() {
  fail=$((fail + 1))
  printf 'FAIL  %s\n' "$1"
}

# Stub vercel: records its working directory, arguments and project env, and never reaches the network.
mkdir -p "$stub"
cat >"$stub/vercel" <<'EOF'
#!/usr/bin/env bash
printf 'cwd=%s args=%s org=%s project=%s\n' "$(pwd -P)" "$*" "${VERCEL_ORG_ID:-}" "${VERCEL_PROJECT_ID:-}" >>"$VERCEL_STUB_LOG"
EOF
chmod +x "$stub/vercel"
export VERCEL_STUB_LOG="$log"
export PATH="$stub:$PATH"
unset SUPERHOST_ORCHESTRATOR MISE_TASK_SKIP_DEPENDS

resolved="$(cd -- "$root" && mise exec -- sh -c 'command -v vercel')" || resolved=""
if [[ $resolved != "$stub/vercel" ]]; then
  echo "abort: inside mise, vercel resolves to '$resolved', not the stub; no deploy case can run safely" >&2
  exit 1
fi

# --- 1. Local DB URL guard (scripts/guard.sh local-db): accept only exact loopback hosts -------------
guard_local() { # guard_local <accept|refuse> <DATABASE_URL> [DATABASE_URL_UNPOOLED]
  local want="$1" url="$2" unpooled="${3:-postgres://postgres:postgres@localhost:5433/superhost}" rc
  DATABASE_URL="$url" DATABASE_URL_UNPOOLED="$unpooled" "$root/scripts/guard.sh" local-db >/dev/null 2>&1
  rc=$?
  if [[ $want == accept && $rc == 0 ]] || [[ $want == refuse && $rc != 0 ]]; then
    ok "local-db $want: $url"
  else
    bad "local-db expected $want, got rc=$rc: $url"
  fi
}
guard_local accept 'postgres://postgres:postgres@localhost:5433/superhost'
guard_local accept 'postgresql://u:p@127.0.0.1:5433/superhost'
guard_local accept 'postgres://u:p@[::1]:5433/superhost'
guard_local accept 'postgres://u:p%40x@localhost/superhost'
guard_local refuse 'postgres://u:p@ep-x.neon.tech/db?x=@localhost:5433'
guard_local refuse 'postgres://postgres:postgres@localhost:5433/superhost?host=ep-x.neon.tech'
guard_local refuse 'postgres://u:p@localhost:5433/db?host=/var/run/postgresql'
guard_local refuse 'postgres://u:p@ep-x.neon.tech:5432/db?hostaddr=203.0.113.7'
guard_local refuse 'postgres://u:p@ep-x.neon.tech/db#@localhost'
guard_local refuse 'postgres://localhost@ep-x.neon.tech/db'
guard_local refuse 'postgres://u:p@localhost:5433@ep-x.neon.tech/db'
guard_local refuse 'postgres://u:p@localhost.evil.test/db'
guard_local refuse 'postgres://u:p@localhost,ep-x.neon.tech/db'
guard_local refuse 'postgres://u:p@ep-x.neon.tech%40localhost:5433/db'
guard_local refuse 'postgres://u:p@ep-x.neon.tech\@localhost:5433/db'
guard_local refuse 'mysql://u:p@localhost/db'
guard_local refuse ''
guard_local refuse 'postgres://postgres:postgres@localhost:5433/superhost' 'postgres://u:p@ep-x.neon.tech/db'

# --- 2. Orchestrator and local-DB guards inside mise, with --skip-deps and MISE_TASK_SKIP_DEPENDS ----
# assert_refused <name> <command...>: must fail, print "refused", and never reach the vercel stub.
assert_refused() {
  local name="$1" rc calls out
  shift
  : >"$log"
  out="$("$@" 2>&1)"
  rc=$?
  calls="$(wc -l <"$log" | tr -d ' ')"
  if ((rc != 0)) && [[ $out == *refused* ]] && ((calls == 0)); then
    ok "$name"
  else
    bad "$name (rc=$rc, stub calls=$calls)"
  fi
}
assert_refused "deploy:web refused without SUPERHOST_ORCHESTRATOR" mise run deploy:web
assert_refused "deploy:web refused with --skip-deps" mise run --skip-deps deploy:web
assert_refused "deploy:web refused with MISE_TASK_SKIP_DEPENDS=1" env MISE_TASK_SKIP_DEPENDS=1 mise run deploy:web
assert_refused "deploy:admin refused with --skip-deps" mise run --skip-deps deploy:admin
assert_refused "deploy:admin refused with MISE_TASK_SKIP_DEPENDS=1" env MISE_TASK_SKIP_DEPENDS=1 mise run deploy:admin
assert_refused "deploy:web refused when SUPERHOST_ORCHESTRATOR=0" env SUPERHOST_ORCHESTRATOR=0 mise run deploy:web
assert_refused "migrate:production refused with --skip-deps" mise run --skip-deps migrate:production
assert_refused "migrate:production refused with MISE_TASK_SKIP_DEPENDS=1" env MISE_TASK_SKIP_DEPENDS=1 mise run migrate:production
assert_refused "deploy:api refused with --skip-deps" mise run --skip-deps deploy:api
assert_refused "deploy:api refused with MISE_TASK_SKIP_DEPENDS=1" env MISE_TASK_SKIP_DEPENDS=1 mise run deploy:api
if [[ -f "$root/backend/.vercel/project.json" ]]; then
  echo "skip  deploy:api unlinked-refusal (backend/.vercel exists in this checkout; the check would deploy via the stub)"
else
  assert_refused "deploy:api refused with SUPERHOST_ORCHESTRATOR=1 and no backend link" env SUPERHOST_ORCHESTRATOR=1 mise run deploy:api
fi
assert_refused "migrate:local refused for ?host= URL with --skip-deps" env DATABASE_URL='postgres://u:p@ep-x.neon.tech/db?x=@localhost:5433' mise run --skip-deps migrate:local
assert_refused "migrate:local refused for remote DATABASE_URL_UNPOOLED with --skip-deps" env DATABASE_URL_UNPOOLED='postgres://u:p@ep-x.neon.tech/db' mise run --skip-deps migrate:local

# --- 3. Deploy wiring: the stub must be called once, from the right directory, with the right project --
# expect_deploy <name> <expected stub line> <command...>
expect_deploy() {
  local name="$1" want="$2" rc calls got
  shift 2
  : >"$log"
  "$@" >"$work/out" 2>&1
  rc=$?
  calls="$(wc -l <"$log" | tr -d ' ')"
  got="$(cat "$log")"
  if ((rc == 0)) && ((calls == 1)) && [[ $got == "$want" ]]; then
    ok "$name"
  else
    bad "$name (rc=$rc, stub calls=$calls, got: $got)"
  fi
}
web_line="cwd=$frontend args=deploy --prod --yes org=team_REPLACE_ME project=prj_REPLACE_WEB"
admin_line="cwd=$frontend args=deploy --prod --yes org=team_REPLACE_ME project=prj_REPLACE_ADMIN"
expect_deploy "deploy:web runs from frontend/ with the web project id" "$web_line" env SUPERHOST_ORCHESTRATOR=1 mise run deploy:web
expect_deploy "deploy:web ignores a wrong VERCEL_PROJECT_ID from the shell" "$web_line" env SUPERHOST_ORCHESTRATOR=1 VERCEL_PROJECT_ID=prj_wrong mise run deploy:web
expect_deploy "deploy:admin runs from frontend/ with the admin project id" "$admin_line" env SUPERHOST_ORCHESTRATOR=1 mise run deploy:admin

# --- 4. rm refuses anything outside ../parbe-<name> (scripts/worktree.sh) ---------------------------
# rm_refused <name> <path that must survive> <command...>: must fail with a "refusing" message, and the
# worktree must still exist and stay registered.
rm_refused() {
  local name="$1" keep="$2" rc out
  shift 2
  out="$("$@" 2>&1)"
  rc=$?
  if ((rc != 0)) && [[ $out == *refusing* ]] && [[ -e $keep ]] &&
    git -C "$main" worktree list --porcelain | grep -qxF "worktree $keep"; then
    ok "$name"
  else
    bad "$name (rc=$rc): $out"
  fi
}

outside="$work/outside-wt"
outside_branch="chore/infra-outside-$$"
# --no-checkout: the pattern check runs before any file is read, and a full checkout can exceed a small
# tmpfs quota (/tmp), which fails with "unable to write file".
created_wts+=("$outside")
created_branches+=("$outside_branch")
if git -C "$main" worktree add -q --no-checkout -b "$outside_branch" "$outside" origin/main >/dev/null 2>&1; then
  rm_refused "rm refuses a worktree outside ../parbe-* (by branch)" "$outside" \
    "$root/scripts/worktree.sh" rm "$outside_branch"
  rm_refused "rm --force refuses a worktree outside ../parbe-* (by path)" "$outside" \
    "$root/scripts/worktree.sh" rm "$outside" --force
  link="$parent/parbe-linktest-$$"
  if ln -s -- "$outside" "$link"; then
    created_links+=("$link")
    rm_refused "rm refuses a ../parbe-* symlink that resolves outside the pattern" "$outside" \
      "$root/scripts/worktree.sh" rm "$link"
  else
    bad "could not create the symlink case in $parent"
  fi
else
  bad "could not create the outside-pattern worktree for the rm cases"
fi
rm_refused "rm refuses the main checkout" "$main" "$root/scripts/worktree.sh" rm "$main"

# Positive: a real task worktree is removed, with its merged branch, by branch name and by relative path
# from a subdirectory (mise runs tasks from the config root; the path must mean what the caller typed).
inside="$parent/parbe-rmtest-$$"
inside_branch="chore/infra-rmtest-$$"
created_wts+=("$inside")
created_branches+=("$inside_branch")
if git -C "$main" worktree add -q -b "$inside_branch" "$inside" origin/main >/dev/null 2>&1; then
  if "$root/scripts/worktree.sh" rm "$inside_branch" >/dev/null 2>&1 &&
    [[ ! -e $inside ]] && ! git -C "$main" show-ref --verify --quiet "refs/heads/$inside_branch"; then
    ok "rm removes a ../parbe-* worktree and its branch (by branch)"
  else
    bad "rm did not remove a ../parbe-* worktree by branch"
  fi
else
  bad "could not create a task worktree for the positive rm case"
fi

inside2="$parent/parbe-rmtest2-$$"
inside2_branch="chore/infra-rmtest2-$$"
created_wts+=("$inside2")
created_branches+=("$inside2_branch")
if git -C "$main" worktree add -q -b "$inside2_branch" "$inside2" origin/main >/dev/null 2>&1; then
  if (cd -- "$frontend" && mise run wt:rm -- "../../parbe-rmtest2-$$") >/dev/null 2>&1 &&
    [[ ! -e $inside2 ]]; then
    ok "rm resolves a relative path from a subdirectory (mise run wt:rm)"
  else
    bad "rm did not resolve a relative path from a subdirectory"
  fi
else
  bad "could not create a task worktree for the relative-path rm case"
fi

# --- 5. Pre-push guard (.husky/pre-push) through git's own hook chain: core.hooksPath -> .husky/_ -> hook ---
# Pushes go to a local bare repository, so nothing reaches the network.
unset HUSKY
hooks="$root/.husky/_"
if [[ ! -x "$hooks/pre-push" ]]; then
  bad "pre-push: $hooks/pre-push is missing (run mise run setup:hooks in this checkout)"
else
  hr="$work/hookrepo"
  hremote="$work/hookremote.git"
  git init -q -b main "$hr"
  git init -q --bare "$hremote"
  git -C "$hr" -c user.name=test -c user.email=test@example.invalid commit -q --allow-empty -m "test: init"
  git -C "$hr" -c tag.gpgSign=false tag -a -m "pre-push test tag" hooktest-tag || bad "pre-push: could not create the test tag"
  git -C "$hr" remote add origin "$hremote"
  # hook_push NAME accept|refuse REFSPEC...: pushes through the real hook chain and checks the outcome.
  hook_push() {
    local name="$1" want="$2" rc
    shift 2
    git -C "$hr" -c core.hooksPath="$hooks" push -q origin "$@" >"$work/hook.out" 2>&1
    rc=$?
    if [[ $want == accept ]] && ((rc == 0)); then
      ok "$name"
    elif [[ $want == refuse ]] && ((rc != 0)) && grep -q 'pre-push: refused' "$work/hook.out"; then
      ok "$name"
    else
      bad "$name (rc=$rc): $(cat "$work/hook.out")"
    fi
  }
  remote_has() { git -C "$hremote" show-ref --verify --quiet "refs/heads/$1"; }

  hook_push "pre-push accepts a feature branch push" accept HEAD:refs/heads/feat/infra-hooktest
  hook_push "pre-push refuses a direct push to main" refuse HEAD:refs/heads/main
  if remote_has main; then
    bad "pre-push: a refused push still reached main"
  else
    ok "pre-push: main is absent from the remote after the refused push"
  fi
  if SUPERHOST_ORCHESTRATOR=1 git -C "$hr" -c core.hooksPath="$hooks" push -q origin HEAD:refs/heads/main \
    >"$work/hook.out" 2>&1; then
    ok "pre-push allows main with SUPERHOST_ORCHESTRATOR=1 (the orchestrator escape)"
  else
    bad "pre-push refused main with SUPERHOST_ORCHESTRATOR=1: $(cat "$work/hook.out")"
  fi
  hook_push "pre-push refuses deleting main" refuse :refs/heads/main
  if remote_has main; then
    ok "pre-push: main survives a refused deletion"
  else
    bad "pre-push: main was deleted from the remote"
  fi
  hook_push "pre-push accepts a tag push" accept refs/tags/hooktest-tag
fi

# --- 6. Merge gate (scripts/merge.sh, mise run pr:merge) -----------------------------------------------
# gh is a stub: it logs each call, answers from fixture files and never reaches GitHub. git fetch is a stub
# that does nothing, so origin/main is the local ref the checks compare with. The title check runs the real
# commitlint, so it needs frontend/node_modules (mise run install).
gate_head="$(git -C "$root" rev-parse --verify --quiet 'origin/main^{commit}')" || gate_head=""
gate_behind="$(git -C "$root" rev-parse --verify --quiet 'origin/main~1^{commit}')" || gate_behind=""
gate_title="chore(infra): local merge gate and main push guard (PR-02)"
gate_fake_head="1111111111111111111111111111111111111111"
if [[ -z $gate_head || -z $gate_behind ]]; then
  bad "merge gate: origin/main and its parent must exist locally (run git fetch origin)"
else
  gate="$work/gate"
  mkdir -p "$gate/bin" "$gate/fx"
  real_git="$(command -v git)"
  cat >"$gate/bin/git" <<EOF
#!/usr/bin/env bash
# Test stub: a fetch never reaches the network. Every other git call runs the real git.
for arg in "\$@"; do
  if [ "\$arg" = fetch ]; then exit 0; fi
done
exec "$real_git" "\$@"
EOF
  cat >"$gate/bin/gh" <<'EOF'
#!/usr/bin/env bash
# Test stub for gh: logs each call, answers from the fixtures in $GH_STUB_DIR and never reaches GitHub.
printf '%s\n' "$*" >>"$GH_STUB_LOG"
fx="$GH_STUB_DIR"
case "$*" in
  "repo view"*) echo "example-owner/parbe" ;;
  "pr view"*mergeable*) cat "$fx/pr-row" ;;
  "pr view"*) cat "$fx/pr-state" ;;
  "pr merge"*) exit "${GH_STUB_MERGE_RC:-0}" ;;
  "api repos/"*"/actions/workflows/ci.yml/runs"*) cat "$fx/ci-row" ;;
  "api --paginate repos/"*"/issues/"*) cat "$fx/comments" ;;
  "api --paginate repos/"*"/pulls/"*) cat "$fx/reviews" ;;
  *) echo "gh stub: unexpected call: $*" >&2; exit 97 ;;
esac
EOF
  chmod +x "$gate/bin/git" "$gate/bin/gh"
  export GH_STUB_LOG="$gate/gh.log" GH_STUB_DIR="$gate/fx"

  b64() { printf '%s' "$1" | base64 | tr -d '\n'; }
  # gate_pr STATE DRAFT BASE HEAD MERGEABLE TITLE: the pr view fixture.
  gate_pr() {
    printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "$4" "$5" "$(b64 "$6")" >"$gate/fx/pr-row"
  }
  # gate_verdict TIMESTAMP BODY / gate_review TIMESTAMP BODY: one row of the comments or reviews fixture.
  gate_verdict() {
    printf '%s\t%s\n' "$1" "$(b64 "$2")" >>"$gate/fx/comments"
  }
  gate_review() {
    printf '%s\t%s\n' "$1" "$(b64 "$2")" >"$gate/fx/reviews"
  }
  # gate_reset: the passing fixture. Open, ready, into main, mergeable, newest CI run success, PASS on the head.
  gate_reset() {
    gate_pr OPEN false main "$gate_head" MERGEABLE "$gate_title"
    printf 'MERGED\n' >"$gate/fx/pr-state"
    printf 'completed\tsuccess\t1\thttps://example.invalid/run/1\n' >"$gate/fx/ci-row"
    : >"$gate/fx/comments"
    : >"$gate/fx/reviews"
    gate_verdict "2026-11-27T10:00:00Z" "$(printf 'VERDICT: PASS\nReviewed head: %s' "$gate_head")"
  }
  # gate_sh COMMAND...: runs COMMAND with the gh and git stubs first on PATH.
  gate_sh() { env PATH="$gate/bin:$PATH" "$@"; }
  # gate_check NAME WANT_RC NEEDLE WANT_MERGE(yes|no) COMMAND...: runs COMMAND from the checkout. The output must
  # contain NEEDLE, and gh must log exactly one "pr merge" (yes) or none (no).
  gate_check() {
    local name="$1" want="$2" needle="$3" want_merge="$4" rc out merges
    shift 4
    : >"$GH_STUB_LOG"
    out="$( (cd -- "$root" && "$@") 2>&1)"
    rc=$?
    merges="$(grep -c '^pr merge' "$GH_STUB_LOG" || true)"
    if ((rc == want)) && [[ $out == *"$needle"* ]] &&
      { { [[ $want_merge == yes ]] && ((merges == 1)); } || { [[ $want_merge == no ]] && ((merges == 0)); }; }; then
      ok "$name"
    else
      bad "$name (rc=$rc, want $want; pr merge calls=$merges): $out"
    fi
  }

  # Arguments and the orchestrator guard. Nothing here may reach gh: a refusal must come before any call.
  gate_reset
  gate_check "merge.sh with no PR number exits 2" 2 "usage:" no gate_sh "$root/scripts/merge.sh"
  gate_check "merge.sh rejects a non-numeric PR number" 2 "digits only" no gate_sh "$root/scripts/merge.sh" abc
  gate_check "merge.sh takes one PR number" 2 "one pull request number expected" no gate_sh "$root/scripts/merge.sh" 1 2
  gate_check "merge.sh rejects an unknown option" 2 "unknown option: --force" no gate_sh "$root/scripts/merge.sh" --force 42
  gate_check "a real merge is refused without SUPERHOST_ORCHESTRATOR" 1 "ORCHESTRATOR ONLY" no gate_sh "$root/scripts/merge.sh" 42
  gate_check "a real merge is refused with SUPERHOST_ORCHESTRATOR=0" 1 "ORCHESTRATOR ONLY" no \
    gate_sh env SUPERHOST_ORCHESTRATOR=0 "$root/scripts/merge.sh" 42
  gate_check "mise run pr:merge is refused without SUPERHOST_ORCHESTRATOR" 1 "ORCHESTRATOR ONLY" no \
    gate_sh mise run pr:merge -- 42
  gate_check "mise run pr:merge --dry-run is refused without SUPERHOST_ORCHESTRATOR" 1 "ORCHESTRATOR ONLY" no \
    gate_sh mise run pr:merge -- 42 --dry-run
  gate_check "mise run --skip-deps pr:merge is refused too" 1 "ORCHESTRATOR ONLY" no \
    gate_sh mise run --skip-deps pr:merge -- 42

  # Each refusal names the failed check and merges nothing (dry run, no orchestrator needed).
  gate_reset
  gate_pr MERGED false main "$gate_head" MERGEABLE "$gate_title"
  gate_check "refuses a PR that is not open" 1 "FAIL  PR is open" no \
    gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  gate_pr OPEN true main "$gate_head" MERGEABLE "$gate_title"
  gate_check "refuses a draft PR" 1 "FAIL  not a draft" no gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  gate_pr OPEN false develop "$gate_head" MERGEABLE "$gate_title"
  gate_check "refuses a PR into another base branch" 1 "FAIL  targets main" no \
    gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  gate_pr OPEN false main "$gate_head" CONFLICTING "$gate_title"
  gate_check "refuses a conflicting PR" 1 "conflicts with origin/main" no gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  gate_pr OPEN false main "$gate_head" UNKNOWN "$gate_title"
  gate_check "refuses a PR whose mergeability GitHub has not computed" 1 "mergeable=UNKNOWN" no \
    gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  gate_pr OPEN false main "$gate_behind" MERGEABLE "$gate_title"
  printf 'completed\tsuccess\t1\thttps://example.invalid/run/1\n' >"$gate/fx/ci-row"
  gate_verdict "2026-11-27T11:00:00Z" "$(printf 'VERDICT: PASS\nReviewed head: %s' "$gate_behind")"
  gate_check "refuses a head that is behind origin/main" 1 "is behind origin/main" no \
    gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  gate_pr OPEN false main "$gate_fake_head" MERGEABLE "$gate_title"
  gate_check "refuses a head that is not in this checkout" 1 "is not in this checkout" no \
    gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  : >"$gate/fx/ci-row"
  gate_check "refuses when CI has no run on the head" 1 "FAIL  CI is green on the head" no \
    gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  printf 'completed\tfailure\t3\thttps://example.invalid/run/3\n' >"$gate/fx/ci-row"
  gate_check "refuses when the CI run failed" 1 "concluded 'failure'" no gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  printf 'in_progress\tnone\t2\thttps://example.invalid/run/2\n' >"$gate/fx/ci-row"
  gate_check "refuses while the CI run is still running" 1 "is in_progress" no gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  : >"$gate/fx/comments"
  gate_check "refuses when no VERDICT names the head" 1 "no VERDICT comment or review names" no \
    gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  : >"$gate/fx/comments"
  gate_verdict "2026-11-27T10:00:00Z" "$(printf 'VERDICT: PASS\nthe head looks good')"
  gate_check "refuses a PASS that does not name the head" 1 "FAIL  latest VERDICT is PASS" no \
    gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  : >"$gate/fx/comments"
  gate_verdict "2026-11-27T10:00:00Z" "$(printf 'VERDICT: CHANGES\nReviewed head: %s' "$gate_head")"
  gate_check "refuses a CHANGES verdict on the head" 1 "is 'CHANGES'" no gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  : >"$gate/fx/comments"
  gate_verdict "2026-11-27T10:00:00Z" "$(printf 'VERDICT: PASS\nReviewed head: %s' "$gate_behind")"
  gate_check "refuses a PASS that names another commit" 1 "FAIL  latest VERDICT is PASS" no \
    gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  : >"$gate/fx/comments"
  gate_verdict "2026-11-27T10:00:00Z" "$(printf 'VERDICT: PASS\nReviewed head: %s' "${gate_head:0:7}")"
  gate_check "refuses a PASS that names only a 7-character prefix of the head" 1 \
    "no VERDICT comment or review names" no gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  : >"$gate/fx/comments"
  gate_verdict "2026-11-27T10:00:00Z" "$(printf 'VERDICT: PASS\nReviewed head: %s' "${gate_head:0:12}")"
  gate_check "refuses a PASS that names only a 12-character prefix of the head" 1 \
    "no VERDICT comment or review names" no gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  gate_verdict "2026-11-27T11:00:00Z" "$(printf 'VERDICT: CHANGES\nReviewed head: %s' "$gate_head")"
  gate_check "refuses when a later CHANGES follows the PASS on the head" 1 "is 'CHANGES'" no \
    gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  gate_pr OPEN false main "$gate_head" MERGEABLE "Merge stuff"
  gate_check "refuses a title that fails commitlint" 1 "FAIL  title passes commitlint" no \
    gate_sh "$root/scripts/merge.sh" --dry-run 42

  # Passing cases. A dry run merges nothing; a real merge pins the head and runs exactly one squash.
  gate_reset
  gate_check "dry run passes every check on a passing PR and merges nothing" 0 "dry run: every check passes" no \
    gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  : >"$gate/fx/comments"
  gate_verdict "2026-11-27T10:00:00Z" "$(printf 'VERDICT: PASS\nReviewed head: %s' "${gate_head^^}")"
  gate_check "dry run accepts the full head SHA written in upper case" 0 "dry run: every check passes" no \
    gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  : >"$gate/fx/comments"
  gate_review "2026-11-27T10:00:00Z" "$(printf 'VERDICT: PASS\nReviewed head: %s' "$gate_head")"
  gate_check "dry run reads the verdict from a pull request review" 0 "dry run: every check passes" no \
    gate_sh "$root/scripts/merge.sh" --dry-run 42
  gate_reset
  gate_check "mise run pr:merge --dry-run passes the guard with SUPERHOST_ORCHESTRATOR=1" 0 \
    "dry run: every check passes" no gate_sh env SUPERHOST_ORCHESTRATOR=1 mise run pr:merge -- 42 --dry-run
  gate_reset
  gate_check "orchestrator merge squashes the passing PR" 0 "merged PR #42" yes \
    gate_sh env SUPERHOST_ORCHESTRATOR=1 "$root/scripts/merge.sh" 42
  if grep -qxF "pr merge 42 --repo example-owner/parbe --squash --delete-branch --match-head-commit $gate_head" \
    "$GH_STUB_LOG"; then
    ok "orchestrator merge pins the gh call to the head commit (--match-head-commit)"
  else
    bad "orchestrator merge did not call gh pr merge with the exact arguments: $(cat "$GH_STUB_LOG")"
  fi
  gate_reset
  gate_check "mise run pr:merge -- 42 merges through the gate with SUPERHOST_ORCHESTRATOR=1" 0 "merged PR #42" yes \
    gate_sh env SUPERHOST_ORCHESTRATOR=1 mise run pr:merge -- 42
  gate_reset
  printf 'OPEN\n' >"$gate/fx/pr-state"
  gate_check "orchestrator merge reports a gh pr merge that did not merge" 1 "after gh pr merge" yes \
    gate_sh env SUPERHOST_ORCHESTRATOR=1 GH_STUB_MERGE_RC=1 "$root/scripts/merge.sh" 42
  gate_reset
  gate_check "orchestrator merge succeeds when gh exits non-zero after merging (local branch cleanup)" 0 \
    "merged PR #42" yes gate_sh env SUPERHOST_ORCHESTRATOR=1 GH_STUB_MERGE_RC=1 "$root/scripts/merge.sh" 42
fi

echo
echo "tooling checks: $pass passed, $fail failed"
((fail == 0))
