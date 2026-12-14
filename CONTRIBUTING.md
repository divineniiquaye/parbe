# Contributing

The rules are in [AGENTS.md](AGENTS.md) §9. This file is the how-to. If the two disagree, AGENTS.md wins.

## Set up

```bash
mise trust && mise install && mise run install && mise run setup:hooks
```

Run this once per checkout or worktree. Husky sets `core.hooksPath` to `.husky/_` in the shared `.git/config`. `git config core.hooksPath` should print `.husky/_`. If it does not, run `mise run setup:hooks` in that checkout.

## Work in a task worktree

```bash
mise run wt:new -- feat/admin-owner-reports   # creates ../parbe-admin-owner-reports from origin/main
cd ../parbe-admin-owner-reports
```

After the PR merges, remove it with `mise run wt:rm -- feat/admin-owner-reports`. Each worktree has its own `target/` and `node_modules/`. Never share them, and never set `CARGO_TARGET_DIR`.

## Branches and commits

Branches are `<type>/<scope>-<slug>`, for example `feat/admin-owner-reports`. One task per branch, one branch per pull request.

Every commit and the pull request title is a Conventional Commit:

```text
<type>(<scope>): <subject>
```

- The header is at most 100 characters, imperative, lower-case, with no full stop.
- The scope is optional. When present it must be one of `web`, `admin`, `ui`, `brand`, `validation`, `api`, `backend`, `db`, `auth`, `infra`, `docs`, `plan`, `deps` or `ci`. `plan` covers `docs/development-plan.md`, `docs/tasks.json` and `AGENTS.md`.
- Types: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`.
- A breaking change adds `!` after the scope and a `BREAKING CHANGE:` footer.

```text
feat(admin): owner occupancy report (NX-04)
feat(api)!: rename the calendar block field

BREAKING CHANGE: `label` is now `title` in every block response.
```

The `commit-msg` hook runs commitlint. To check a whole branch: `cd frontend && pnpm exec commitlint --from origin/main --to HEAD`. Never bypass hooks with `--no-verify`.

## Before you push

1. Claim the task: set its row in `docs/status/<lane>.md` to `in_progress` and note the branch.
2. Change only the task card's `paths`.
3. Run `mise run fmt` to fix formatting. There is no local CI run: GitHub CI runs the checks (`scripts/ci.sh`) on the pull request.
4. Commit with explicit paths: `git add <path> && git commit -m "…"`. Never `git add -A`.
5. Push feature branches only. The `pre-push` hook refuses any push to `refs/heads/main`. Only the orchestrator pushes `main`, with `SUPERHOST_ORCHESTRATOR=1`.

## Pull requests

```bash
git push -u origin feat/admin-owner-reports
gh pr create --base main --title "feat(admin): owner occupancy report (NX-04)" \
  --body-file <filled copy of .github/pull_request_template.md>
# A non-draft PR starts its first run when it opens. Dispatch only after a later push:
gh workflow run ci.yml --ref feat/admin-owner-reports
```

- The title is a Conventional Commit that ends with the task id. The squash commit on `main` takes that title.
- Open at most four pull requests across all agents. Pick up review fixes before opening a fifth.
- A push to a branch starts no CI run. After each later push, start one on the new head with `gh workflow run ci.yml --ref <branch>`, and wait for it to conclude `success`. The run that starts when a non-draft pull request opens covers the first head.
- `.github/workflows/ci.yml` runs the check and test jobs (frontend and backend) and `commits` when a pull request opens or leaves draft, and when someone starts it by hand. A merge to `main` runs only the build jobs (frontend build, backend build). Each side runs only when its code changed (frontend for `frontend/`, backend for `backend/` and `scripts/guard.sh`, both for `mise.toml`, `scripts/ci.sh` and `ci.yml`), so a docs-only change runs only `commits`. Runs are billed (the repository is private), so a branch push starts none.
- Branch protection is unavailable on this plan (HTTP 403), so the merge gate below is the control on `main`.
- Fix every `BLOCKER` and push new commits. Do not amend or force-push once review has started.

## Review and merge

A fresh `claude-opus-5-5` run at `medium` effort reviews each head commit. It posts one pull request comment in this shape:

```text
VERDICT: PASS | CHANGES
Reviewed head: <full 40-character head SHA>

BLOCKER  <file:line>  <defect, and what it breaks>
SHOULD   <file:line>  <defect>
NIT      <file:line>  <wording or style>
```

The merge gate reads the latest verdict that names the full head SHA. A `CHANGES` posted after a `PASS` blocks the merge, and a `PASS` for an older commit does not count. A prefix of the SHA does not count either.

Only the orchestrator merges, with `mise run pr:merge -- <n>` (it needs `SUPERHOST_ORCHESTRATOR=1`). The merge runs only when all four hold for the head commit:

- the PR is open, not a draft, targets `main`, is mergeable, and its head contains `origin/main`;
- the newest CI run for the head commit concluded `success`;
- the latest `VERDICT:` naming the head is `PASS`;
- the title passes commitlint.

It then runs `gh pr merge --squash --delete-branch --match-head-commit <head>`, so a push after the checks makes GitHub refuse the merge. Anyone can run `scripts/merge.sh <n> --dry-run`, which runs the same checks and merges nothing. Authors never merge.

## Keep the branch current

Rebase your own branch with `git rebase origin/main`. Push with `git push --force-with-lease` only before review has started. Never force-push `main`, and never rebase a branch someone else is working on.

## Limits

The merge gate, the CI check and the `VERDICT:` comments are process controls, not security controls. Every agent and the orchestrator post through one GitHub account, so GitHub cannot tell a reviewer's `PASS` from one the author posted. `git push --no-verify`, a checkout without `.husky/_`, or a direct API ref write also bypasses the hook. `--no-verify` is forbidden by policy. The gate and the hook catch mistakes and stop a merge that skipped a step. Do not count them as protection for `main`.
