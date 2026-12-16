# Operations

Setup, configuration, data, CI and deployment. For how the code is organized, read
[architecture.md](architecture.md).

## 1. Prerequisites

- [mise](https://mise.jdx.dev), which installs the pinned Node, pnpm, Rust and the build cache (`mise.toml`).
- Docker, for the local PostgreSQL 17 container (`backend/compose.yaml`).
- Git, with the hooks installed once per checkout.

## 2. First run

```sh
mise trust
mise install
mise run install        # frozen pnpm install
mise run setup:hooks    # husky git hooks
mise run db:up          # PostgreSQL 17 on 127.0.0.1:5433
cp backend/.env.example backend/.env.local
cp frontend/apps/admin/.env.example frontend/apps/admin/.env.local
cp frontend/apps/web/.env.example frontend/apps/web/.env.local
mise run migrate:local  # Rust migrations, then Better Auth tables
mise run seed:local     # demo accounts and one demo organization
```

Then run the three processes, each in its own terminal:

```sh
mise run dev:api        # Rust API on http://localhost:8080
mise run dev:admin      # admin app on http://localhost:3001
mise run dev:web        # public site on http://localhost:3000
```

The demo accounts and their password are defined in `frontend/apps/admin/scripts/seed-auth.ts`. Change
them before any shared environment uses the seed.

## 3. Configuration

Each package lists every variable it reads in its `.env.example`. Copy it to `.env.local`, which is
gitignored, and fill it in. Never commit a real value, and never commit a `.env*` file other than an example.

| File | Read by | Holds |
| --- | --- | --- |
| `backend/.env.example` | the API and the `migrate`/`seed` binaries | `APP_ENV`, `PORT`, `RUST_LOG`, `API_CORS_ORIGINS`, `API_RATE_LIMIT_REQUESTS`, `API_RATE_LIMIT_ORG_REQUESTS`, `API_RATE_LIMIT_WINDOW_SECONDS`, `API_TRUST_PROXY`, `DATABASE_URL`, `DATABASE_URL_UNPOOLED`, `BETTER_AUTH_JWKS_URL`, `BETTER_AUTH_ISSUER`, `BETTER_AUTH_AUDIENCE`, `WEB_URL`, `ADMIN_URL` |
| `frontend/apps/admin/.env.example` | the admin app | database URLs, `BETTER_AUTH_SECRET`, `BETTER_AUTH_URL`, `PARBE_API_URL`, `NEXT_PUBLIC_WEB_URL`, `APP_ENV`, `WEB_ORIGINS`, `AUTH_PROXY_TOKEN`, `AUTH_COOKIE_DOMAIN` |
| `frontend/apps/web/.env.example` | the public site | `NEXT_PUBLIC_WEB_URL`, for links, the sitemap and `robots.txt`, and the same auth settings as the admin app, for its proxy |

Two of the rules that matter most:

- `DATABASE_URL` is the pooled connection the API uses. `DATABASE_URL_UNPOOLED` is the direct connection the
  migrations use. Use the same value locally.
- `BETTER_AUTH_SECRET` must be 32 or more random bytes (`openssl rand -base64 32`). The admin app refuses to
  start in production without it.

`mise run dev:api` supplies working local defaults for the API, so a fresh checkout needs no edits to run it.

## 4. Database

- Migrations live in `backend/crates/parbe/migrations` and run with `mise run migrate:local`, or in
  production with `mise run migrate:production` (orchestrator only).
- The Rust migrations create the `app` schema. The Better Auth tables live in `public` and are migrated by
  `pnpm -C frontend --filter @parbe/admin auth:migrate`.
- Migrations run as a separate step before a deploy, never when the API starts.
- DB-backed Rust tests use `#[sqlx::test]`, which creates a fresh database per test and applies every
  migration. They need `DATABASE_URL` to point at a server where the test user can create databases, and
  they fail rather than skip when the server is unreachable.

## 5. Checks and tests

| Command | Runs |
| --- | --- |
| `mise run check` | Backend format and clippy, then frontend typecheck, lint and format. |
| `mise run test` | Backend tests against the local database, then frontend unit tests. |
| `mise run build` | The release API binary and the production builds of both apps. |
| `mise run fmt` | Formats both halves. |
| `mise run test:tooling` | Regression checks for the local merge gate and worktree scripts. Stubs `vercel` and `gh`, so it never deploys or merges. |

Commands run through mise, so CI and local runs use the same toolchain versions.

## 6. CI

`.github/workflows/ci.yml` runs frontend and backend jobs. Each job calls `scripts/ci.sh`, which calls mise
tasks; the scripts hold no logic of their own.

- Pull requests run the check and test jobs, plus a commit check on every commit and the PR title.
- A merge to `main` runs the build jobs.
- Dependency update pull requests come from `.github/dependabot.yml`, with a 14-day cooldown.

## 7. Git hooks

`mise run setup:hooks` installs husky hooks:

- **pre-commit**: lint-staged for the frontend, and `cargo fmt --check` when Rust files are staged.
- **commit-msg**: commitlint, which requires Conventional Commits and a scope from
  `frontend/commitlint.config.mjs`.
- **pre-push**: refuses any push to `main`. Only the orchestrator sets `PARBE_ORCHESTRATOR=1`, and only
  for the merge gate.

## 8. Merging

`scripts/merge.sh <pr>` squash-merges a pull request only when every condition holds for the head commit:
the pull request is open, not a draft, targets `main` and is mergeable; the newest CI run for that exact head
succeeded; the title passes commitlint. `--dry-run` runs every check and merges nothing. A real merge needs
`PARBE_ORCHESTRATOR=1`.

## 9. Lanes and worktrees

Parallel work happens in lanes: one branch in its own checkout. `mise run wt:new <type>/<scope>-<slug>` creates
one from `origin/main` in a sibling directory named `parbe-<scope>-<slug>`. `mise run wt:rm` removes it after
the merge, refusing if it holds unpushed commits. Each lane has its own `target/` and its own local env files.
`scripts/worktree.sh` writes local-only env files with fresh random secrets, and never copies a production
value from another checkout.

## 10. Build cache

Rust builds run through [kache](https://github.com/kunobi-ninja/kache), a compiler cache that mise installs and
sets as `RUSTC_WRAPPER`. `mise run cache:doctor` checks it is active. The store is capped by `KACHE_MAX_SIZE`
(20 GiB locally), which kache enforces while its daemon runs (`mise run cache:daemon`). `kache init` is never
run, and `target/` is never shared between checkouts.

## 11. Deployment

Deploys use Vercel. Each deployable has a Vercel project, and the team and project ids come from the
environment, so this repository pins none of them:

| Deployable | Built from | Ids |
| --- | --- | --- |
| API (container runtime) | `backend/`, using `backend/Dockerfile.vercel` | `backend/.vercel/project.json` (run `vercel link` once in `backend/`) |
| Admin app | `frontend/` | `VERCEL_ORG_ID`, `VERCEL_PROJECT_ID_ADMIN` |
| Public site | `frontend/` | `VERCEL_ORG_ID`, `VERCEL_PROJECT_ID_WEB` |

`mise run deploy:api`, `deploy:admin` and `deploy:web` run only in the orchestrator's environment
(`PARBE_ORCHESTRATOR=1`). To deploy to a different host, change the `deploy:*` tasks in `mise.toml` and the
`Dockerfile.vercel` for the API. The API reads its settings from the variables in `backend/.env.example`.

The recommended production order is: migrate, then deploy the API, then the apps. Migrations never run on API startup.

## 12. Operating rules

- Logs never contain tokens, cookies, query strings or secret values. Keep it that way when adding logging.
- Audit rows record every write. Do not delete them from application code.
- Rotate `BETTER_AUTH_SECRET` and `AUTH_PROXY_TOKEN` by changing the environment and redeploying both apps
  together, since they must match.
