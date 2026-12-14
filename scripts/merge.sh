#!/usr/bin/env bash
# Merge gate (PR-02). Squashes PR <n> only when, for the PR's current head: it is open, not a draft, targets main and is mergeable;
# the newest GitHub `ci` run for the head (.github/workflows/ci.yml) concluded success; the latest VERDICT naming the full head SHA
# says PASS; and the title passes commitlint.
# Usage: scripts/merge.sh [--dry-run] <pr-number>. A real merge needs SUPERHOST_ORCHESTRATOR=1; --dry-run runs every check and merges nothing.
# Exit 0 merged (or dry run passes), 1 refused or failed, 2 bad arguments or a missing tool.
set -euo pipefail

usage() {
  echo "usage: scripts/merge.sh [--dry-run] <pr-number>" >&2
}

dry_run=0
pr=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --dry-run)
      dry_run=1
      shift
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    -*)
      echo "scripts/merge.sh: unknown option: $1" >&2
      usage
      exit 2
      ;;
    *)
      if [ -n "$pr" ]; then
        echo "scripts/merge.sh: one pull request number expected" >&2
        usage
        exit 2
      fi
      pr="$1"
      shift
      ;;
  esac
done

if [ -z "$pr" ]; then
  usage
  exit 2
fi
if ! [[ "$pr" =~ ^[0-9]+$ ]]; then
  echo "scripts/merge.sh: the pull request number must be digits only" >&2
  usage
  exit 2
fi

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"

# A real merge is orchestrator-only. The guard runs before any GitHub call, so a refusal sends nothing.
if [ "$dry_run" -eq 0 ]; then
  "$root/scripts/guard.sh" orchestrator
fi

for tool in gh git mise; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "scripts/merge.sh: $tool is not installed" >&2
    exit 2
  fi
done

failures=0

ok() {
  printf '  ok    %s\n' "$1"
}

# refuse_check NAME DETAIL: prints a failed check and its detail (each line indented), then counts it.
refuse_check() {
  local line
  printf '  FAIL  %s\n' "$1"
  while IFS= read -r line; do
    printf '        %s\n' "$line"
  done <<<"$2"
  failures=$((failures + 1))
}

repo="$(cd -- "$root" && gh repo view --json nameWithOwner --jq .nameWithOwner)"
pr_row="$(gh pr view "$pr" --repo "$repo" \
  --json state,isDraft,baseRefName,headRefOid,mergeable,title \
  --jq '[.state, (.isDraft | tostring), .baseRefName, .headRefOid, .mergeable, (.title | @base64)] | @tsv')" ||
  {
    echo "scripts/merge.sh: could not read PR #$pr in $repo" >&2
    exit 1
  }
IFS=$'\t' read -r pr_state pr_draft base_ref head_sha mergeable title_b64 <<<"$pr_row"
title="$(printf '%s' "$title_b64" | base64 --decode)"
if ! [[ "$head_sha" =~ ^[0-9a-f]{40}$ ]]; then
  echo "scripts/merge.sh: could not read the head commit of PR #$pr" >&2
  exit 1
fi

echo "merge gate: PR #$pr at ${head_sha:0:7}, base $base_ref: $title"

git -C "$root" fetch -q origin || {
  echo "scripts/merge.sh: git fetch origin failed; nothing merged" >&2
  exit 1
}
if ! git -C "$root" cat-file -e "$head_sha^{commit}" 2>/dev/null; then
  git -C "$root" fetch -q origin "pull/$pr/head" 2>/dev/null || true
fi
origin_main="$(git -C "$root" rev-parse --verify --quiet 'origin/main^{commit}')" || {
  echo "scripts/merge.sh: origin/main is not fetched; nothing merged" >&2
  exit 1
}

echo "checks:"

# 1. The pull request itself.
if [ "$pr_state" = OPEN ]; then
  ok "PR is open"
else
  refuse_check "PR is open" "PR #$pr is $pr_state. Only an open pull request merges."
fi
if [ "$pr_draft" = false ]; then
  ok "not a draft"
else
  refuse_check "not a draft" "PR #$pr is a draft. Mark it ready for review."
fi
if [ "$base_ref" = main ]; then
  ok "targets main"
else
  refuse_check "targets main" "PR #$pr targets $base_ref, not main."
fi
case "$mergeable" in
  MERGEABLE)
    ok "mergeable"
    ;;
  CONFLICTING)
    refuse_check "mergeable" "PR #$pr conflicts with origin/main. Rebase the branch on origin/main, resolve, push, then start CI on the new head: gh workflow run ci.yml --ref <branch>"
    ;;
  *)
    refuse_check "mergeable" "GitHub reports mergeable=$mergeable for PR #$pr. Wait a minute, then run this again."
    ;;
esac
if ! git -C "$root" cat-file -e "$head_sha^{commit}" 2>/dev/null; then
  refuse_check "head contains origin/main" "head ${head_sha:0:7} is not in this checkout. Fetch the branch, then run this again."
elif git -C "$root" merge-base --is-ancestor "$origin_main" "$head_sha"; then
  ok "head ${head_sha:0:7} contains origin/main"
else
  refuse_check "head contains origin/main" "head ${head_sha:0:7} is behind origin/main. Run: git rebase origin/main, push, start CI on the new head (gh workflow run ci.yml --ref <branch>), then run this gate again."
fi

# 2. GitHub CI on exactly this head: the newest `ci` run for the head must have completed with conclusion success.
# A run starts when the pull request opens or leaves draft, or by hand: gh workflow run ci.yml --ref <branch>.
run_row="$(gh api "repos/$repo/actions/workflows/ci.yml/runs?head_sha=$head_sha&per_page=20" \
  --jq '[.workflow_runs[] | select(.head_sha == "'"$head_sha"'")] | if length == 0 then empty else (sort_by(.created_at) | last | [.status, (.conclusion // "none"), (.id | tostring), .html_url] | @tsv) end')"
if [ -z "$run_row" ]; then
  refuse_check "CI is green on the head" "no CI run on head ${head_sha:0:7}. Start one: gh workflow run ci.yml --ref <branch>, wait for it to pass, then run this again."
else
  IFS=$'\t' read -r run_status run_conclusion run_id run_url <<<"$run_row"
  if [ "$run_status" != completed ]; then
    refuse_check "CI is green on the head" "CI run $run_id on ${head_sha:0:7} is $run_status. Wait for it to finish, then run this again: $run_url"
  elif [ "$run_conclusion" = success ]; then
    ok "CI run $run_id is success on ${head_sha:0:7}"
  else
    refuse_check "CI is green on the head" "CI run $run_id on ${head_sha:0:7} concluded '$run_conclusion'. Fix the failing job, push, then start a new run: gh workflow run ci.yml --ref <branch> ($run_url)"
  fi
fi

# 3. The latest VERDICT that names this head wins (comments and reviews are read oldest first).
comments="$(gh api --paginate "repos/$repo/issues/$pr/comments" \
  --jq '.[] | "\(.created_at)\t\((.body // "") | @base64)"')"
reviews="$(gh api --paginate "repos/$repo/pulls/$pr/reviews" \
  --jq '.[] | select(.submitted_at != null) | "\(.submitted_at)\t\((.body // "") | @base64)"')"
verdict_rows="$(printf '%s\n%s\n' "$comments" "$reviews" | sort)"
reviewed_re='^[[:space:]]*Reviewed head:[[:space:]]*([0-9A-Fa-f]{40})[[:space:]]*$'
found_head=0
verdict_word=""
verdict_when=""
while IFS=$'\t' read -r when body_b64; do
  [ -n "$when" ] || continue
  body="$(printf '%s' "$body_b64" | base64 --decode)" || continue
  first=""
  named=""
  while IFS= read -r line; do
    if [ -z "$first" ] && [[ $line =~ [^[:space:]] ]]; then
      first="$line"
    fi
    if [ -z "$named" ] && [[ $line =~ $reviewed_re ]]; then
      named="${BASH_REMATCH[1]}"
    fi
  done <<<"$body"
  first="${first#"${first%%[![:space:]]*}"}"
  case "$first" in
    VERDICT:*) ;;
    *) continue ;;
  esac
  named="$(printf '%s' "$named" | tr 'A-F' 'a-f')"
  if [ "$named" = "$head_sha" ]; then
    found_head=1
    verdict_word="${first#VERDICT:}"
    verdict_word="${verdict_word//[[:space:]]/}"
    verdict_when="$when"
  fi
done <<<"$verdict_rows"
if [ "$found_head" -eq 0 ]; then
  refuse_check "latest VERDICT is PASS" "no VERDICT comment or review names 'Reviewed head: $head_sha'. The line must carry the full 40-character SHA; a prefix does not count. The fresh reviewer must review this head (CONTRIBUTING.md, Review)."
elif [ "$verdict_word" = PASS ]; then
  ok "latest VERDICT on ${head_sha:0:7} is PASS (posted $verdict_when)"
else
  refuse_check "latest VERDICT is PASS" "the latest VERDICT on ${head_sha:0:7} is '$verdict_word' (posted $verdict_when), not PASS. Fix the BLOCKER items, push, and get a new review of the new head."
fi

# 4. The title is the squash commit subject, so it must be a Conventional Commit.
if [ -x "$root/frontend/node_modules/.bin/commitlint" ]; then
  if title_out="$(cd -- "$root/frontend" && printf '%s\n' "$title" | mise exec -- pnpm exec commitlint 2>&1)"; then
    ok "title passes commitlint"
  else
    refuse_check "title passes commitlint" "'$title' fails frontend/commitlint.config.mjs:
$title_out"
  fi
else
  refuse_check "title passes commitlint" "frontend/node_modules is missing in $root. Run: mise run install"
fi

echo
if [ "$failures" -gt 0 ]; then
  echo "refused: $failures check(s) failed for PR #$pr at ${head_sha:0:7}; nothing merged." >&2
  exit 1
fi
if [ "$dry_run" -eq 1 ]; then
  echo "dry run: every check passes. A real merge would squash PR #$pr at ${head_sha:0:7}; nothing was merged."
  exit 0
fi

merge_rc=0
gh pr merge "$pr" --repo "$repo" --squash --delete-branch --match-head-commit "$head_sha" || merge_rc=$?
merged_state="$(gh pr view "$pr" --repo "$repo" --json state --jq .state)"
if [ "$merged_state" != MERGED ]; then
  echo "scripts/merge.sh: PR #$pr is $merged_state after gh pr merge (exit $merge_rc). Check it on GitHub." >&2
  exit 1
fi
echo "merged PR #$pr at ${head_sha:0:7} (squash)."
if [ "$merge_rc" -ne 0 ]; then
  echo "note: gh pr merge exited $merge_rc after the merge. The local branch may still exist: mise run wt:rm -- <branch>" >&2
fi
