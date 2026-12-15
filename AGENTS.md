# AGENTS.md

Guidance for anyone working in this repository, human or automated. It names no coding tool, model or
review tool: use whatever you prefer, as long as the rules below hold. Read it before changing code.

## 1. Read first

1. This file.
2. [README.md](README.md): what the platform is and how it is laid out.
3. [docs/architecture.md](docs/architecture.md): the rules the code follows. If the code and this document
   disagree, fix one of them in the same change.
4. [DESIGN.md](DESIGN.md): the design reference. Read it before any change that affects what the interface
   looks like or how it behaves.
5. [docs/operations.md](docs/operations.md): setup, configuration, CI and deployment.
6. [CONTRIBUTING.md](CONTRIBUTING.md): branches, commits, pull requests and the merge gate.

Read only the code your change touches, plus the rules above. Do not rewrite unrelated code to make a change
look tidier.

## 2. Lanes and the orchestrator

- Work happens in **lanes**: one branch in its own worktree (`mise run wt:new <type>/<scope>-<slug>`). Lanes
  run in parallel, and each one is one reviewable pull request.
- Anyone may open a pull request. Only the **orchestrator** merges. The orchestrator runs
  `scripts/merge.sh`, sets `PARBE_ORCHESTRATOR=1`, and is the only role that deploys or runs production
  migrations. Anyone else who needs a merge asks the orchestrator.
- A change is ready to merge only when its pull request is not a draft, CI concluded success on the exact head
  commit, the title passes commitlint, and a reviewer has approved it.
- Keep a lane to one concern. A lane that grows past its concern is split into two.

## 3. Architecture rules

These are the rules reviewers check first. [docs/architecture.md](docs/architecture.md) has the detail.

1. **Layers.** Routes parse input and call a service. Services hold business logic and take an `Actor`
   (user, organization, role). Repositories hold SQL only.
2. **Organization scope.** Every query on an organization-scoped table filters by `org_id`, including reads.
3. **Authorization.** Roles come from the membership in the organization named by `X-Org-Id`, never from a
   token claim. Checks run in the service layer, not in the route or the UI.
4. **One transaction, one audit row.** A write runs in one transaction and calls `audit::write` once, in that
   transaction.
5. **Schema.** The Rust API writes only the `app` schema. Better Auth owns `public`. Migrations are
   append-only once committed; a change is a new numbered file.
6. **Frontend split.** `apps/*/app` holds routes only. Logic lives in `apps/*/features/<name>/`, exported
   through its `index.ts`.
7. **Server actions** return `{ ok: true, data }` or `{ ok: false, error }`.
8. **The browser never calls the Rust API.** Server code calls it with a token obtained on the server.
9. **Shared UI** comes from `packages/ui`, with tokens from `packages/brand`. Do not hard-code colours or
   spacing in a feature. Every visual choice follows [DESIGN.md](DESIGN.md).
10. **Comments explain why, not what.** Add a comment only when the code cannot say it: a reason, a constraint,
    a consequence that is easy to miss, or a link to a rule or an issue. Do not restate what the code does,
    narrate a change ("added", "now", "fixed"), leave code commented out, or write a doc comment that repeats a
    name. When code changes, update or remove the comments it makes wrong.

## 4. Things you must not do

- Commit a secret, or a `.env*` file other than an `.env.example`. Never print or log a secret, token,
  cookie or query string.
- Trust a role or an organization id from a token, a form or a URL without checking the membership.
- Write a query without `org_id` on an organization-scoped table.
- Edit a migration that has been committed. Add a new one.
- Run migrations on API startup, or deploy from a lane. Deployment is the orchestrator's task.
- Push to `main` directly. Open a pull request.
- Bypass the hooks with `--no-verify`, or skip the pre-push guard.
- Rewrite published history on a shared branch. A force push is for an explicit, agreed history rewrite only.
- Log or return a stack trace, a database error or a secret to a client. Errors return the envelope in
  [docs/architecture.md](docs/architecture.md) section 6.

## 5. Commands

Run these through `mise run`, so the pinned toolchains are used.

| Task | When |
| --- | --- |
| `mise run check` | Before every commit. Formats, lints and typechecks both halves. |
| `mise run test` | Before every push. Rust tests need the local database (`mise run db:up`). |
| `mise run fmt` | To format. |
| `mise run dev:api`, `dev:admin`, `dev:web` | To run the platform locally. |
| `mise run migrate:local`, `seed:local` | To prepare the local database. |

A check that cannot run in your environment is reported as not run, with the reason. It is not reported as
passing.

## 6. Definition of done

- The change does what its pull request says, and no more.
- New behaviour has tests: an integration test for each new route or rule, including the authorization
  cases (no token, a non-member, a member without the role).
- `mise run check` and `mise run test` pass, or the failure is explained in the pull request.
- Docs that describe changed behaviour are updated, including `docs/architecture.md` when a rule or table
  changes and `.env.example` when a variable changes.
- A UI change meets the checklist in [DESIGN.md](DESIGN.md), section 11.
- Each commit passes commitlint. The title is a Conventional Commit.
- The pull request description says how it was tested and what could break.

## 7. Commits and pull requests

- Conventional Commits: `type(scope): summary`, in the imperative, lowercase, under 100 characters.
- Types: `feat`, `fix`, `chore`, `docs`, `ci`, `test`, `refactor`, `build`, `perf`, `style`, `revert`.
- Scopes are listed in `frontend/commitlint.config.mjs`: `web`, `admin`, `ui`, `brand`, `validation`, `api`,
  `backend`, `db`, `auth`, `infra`, `docs`, `deps`, `ci`. Add a scope there when a new area needs one.
- A commit message describes the change, not the process that produced it.
