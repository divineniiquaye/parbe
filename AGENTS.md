# AGENTS.md — Ebaar Homes (codebase `superhost`)

You are one coding agent in a lane-based build of **Ebaar Homes** (formerly SuperHost) in this repository. Ebaar Homes Limited runs its own short-let homes: a guest booking website (`apps/web`), a staff admin portal (`apps/admin`) and a Rust API. Internal names (`@superhost/*`, `superhost*` crates, Vercel projects) stay; every user-facing string says Ebaar Homes (`development-plan.md` §13.1). Read this file, then your task card in `docs/tasks.json`. Do only your task.

> **Lanes L1–L5** work directly on `main` (§5). **Lanes L6 onward, including L10, L11, L12 and L13** (start only after `DP-04` is done) work on branches and pull requests with Conventional Commits — see §9; where §9 and §5/§7 differ, §9 wins for L6+.

## 1. Read order

1. This file.
2. `docs/development-plan.md` — scope, tree, stack (latest releases), flows, env, gates; **§13 for the Ebaar pivot (lane L10)**; **§14 for guest engagement (lane L11)**; **§16 for notifications, integrations and phone input (lane L13)**; **§17 for admin operations, finance and utilities (lane L14)**.
3. The contract(s) your task cites: `docs/contracts/data-model.md`, `api.md`, `providers.md`, `design-tokens.md` (+ `docs/design/DESIGN.md` for layout language only; its colours are retired).
4. `docs/tasks.json` — your task's `paths`, `depends_on`, `acceptance`.
5. `docs/status/<your lane>.md` and any `docs/reviews/<task-id>.md` for your task.

Do not read the whole repo. Read your paths and the contracts.

## 2. Architecture rules

1. **Contracts win.** If code and a contract disagree, the contract is right. If the contract is wrong or missing something, write `docs/status/requests-<lane>.md` (proposed diff + reason) and continue with the contract as written. Never edit `docs/contracts/*` yourself.
2. **Rust is a resource server.** Verify Better Auth JWTs (EdDSA via JWKS, `iss`/`aud` = the auth host `https://app.ebaarhomes.com`). One login serves guests and staff (`api.md` §0.2): `/v1/guest/*` needs only a valid token, org routes also need membership. `/internal/*` takes only `INTERNAL_SERVICE_TOKEN`, except `GET /internal/cron/tick`, which takes only `CRON_SECRET` (L11). `/v1/chat/visitor/*` and `POST /v1/web/analytics/page-views` take `WEB_SERVICE_TOKEN` (web server only, `api.md` §21.2). Never issue tokens, never trust a role or org from the token; the public and guest APIs resolve the storefront org server-side.
3. **Authorization in services.** Routes parse/serialize only; services take `&Actor { user_id, org_id, role }` and enforce `data-model.md` §7; repos contain SQL only and always filter by `org_id`. Another org's row is `404`. (L10: `X-Org-Id` must be the storefront org, else `403`; a non-storefront org's row requested through the storefront header is still `404`. Tests create foreign rows with `insert_other_org`.)
4. **Rust layout:** `crates/superhost/src/features/<f>/{mod,routes,service,repo,dto,error}.rs`. No SQL in routes, no Axum types in services. Cross-feature calls go service → service, never into another feature's repo. Shared primitives in `superhost-domain`. The `api` crate composes; it holds no business rules.
5. **SQLx runtime queries only** (`sqlx::query_as::<_, Row>(…)`), no `query!` macros. Migrations are append-only once committed.
6. **Every write** = one transaction + one `audit::write` row. Secrets redacted.
7. **Frontend:** `apps/*/app/` holds routes only; logic lives in `features/<f>/` with an `index.ts` public API; no deep imports across features; `packages/*` never import from `apps/*`; apps never import each other.
8. **Admin and web data flow:** server components fetch via each app's `lib/api.ts` (server-only); mutations are server actions returning `{ ok, data | error }`; forms are RHF + Zod (`@superhost/validation`) with `useActionState`. The browser never calls the Rust API. No TanStack Query, no global client store. Better Auth config shared by both apps lives in `@superhost/auth` (server-only).
   **The one exception (L11):** browser code may open exactly one WebSocket, the chat socket of `api.md` §24, to the URL returned by a server action together with a one-time ticket; the ticket goes in the first frame, never in the URL; the socket is push-only (all writes stay server actions → API); it is opened only while the chat panel or the admin inbox is open, and the UI falls back to server-action polling. No other browser call to the API, no `NEXT_PUBLIC_*` API URL, no CORS.
   **OneSignal (L13):** the browser may load the OneSignal Web SDK and talk to OneSignal (not to our API) only for web push, only for a signed-in user who turned push on (`providers.md` §11.5); the subscription id reaches the API through a server action. The browser never calls OneSignal's REST API and never holds an App API key.
9. **UI:** only `@superhost/ui` + `@superhost/brand` + Tailwind utilities from the tokens (`design-tokens.md` §3, the Ebaar palette). No new colors, no `shadow-*`, no hex literals in app code, body text `text-slate`, display type uppercase Anton ≥40px, no text in a pair that fails the contrast table (§3.1). No native `<select>` or date inputs once EB-04 lands; use the `@superhost/ui` pickers.
10. **Dependencies:** only the packages/crates listed in `development-plan.md` §3, each at its latest release (the plan's versions are a snapshot). Dependabot proposes updates. A package the plan does not list needs a request; do not add it.

## 3. Stack and commands

- Rust edition 2024, cargo 1.99, Axum 0.8.9, Tokio 1.54, SQLx 0.9.1 (Postgres), jsonwebtoken 12, reqwest 0.13, time, uuid, thiserror, tracing.
- Versions below are the plan's snapshot; track the latest release (`development-plan.md` §3). Node 26, pnpm 12.16.1, Next.js 16.4.6 (App Router, `proxy.ts` not `middleware.ts`), React 19.3.1, Tailwind 4.3.5, TypeScript 6.0.3 (not 7: `docs/development-plan.md` §3.1), Base UI 1.9.0, Motion 14, Lucide, RHF + Zod 4, Better Auth 1.7.28 (admin **and** web), `@vercel/blob` 2.9.0, oxlint + oxfmt; from L10: `react-day-picker` 10.0.2 (`packages/ui` only), crate `aes-gcm` (`superhost`), new crate `superhost-connectors` (Plunk, AppStract SMS); from GE-09: axum feature `ws` (no other new crate or npm package in L11); from NT-01: `libphonenumber-js` 1.13.16 in `packages/validation` and `packages/ui` only, imported as `libphonenumber-js/min` (apps use `PhoneInput` and `@superhost/validation` phone helpers, never the package); from NT-10/NT-11: the **OneSignal Web SDK v16 loaded from `cdn.onesignal.com`** (no npm package, no `react-onesignal`). No other new crate or npm package in L13.

From `TQ-07` on, root `mise.toml` is the single entry point: it pins the toolchains (node 26.13.1, pnpm 12.16.1, rust 1.99.1, kache 2.1.1) and every task, and CI runs the same tasks. Prefer `mise run <task>` over the raw commands below; the raw commands remain valid (and are all there is before `TQ-07` lands).

```bash
mise install && mise run install && mise run setup:hooks   # toolchains, locked deps, git hooks
mise run check            # check:backend (fmt, clippy -D warnings) + check:frontend (typecheck, lint, format)
mise run test             # test:backend (needs mise run db:up) + test:frontend
mise run build            # build:backend + build:frontend
mise run db:up            # local postgres:17 on 127.0.0.1:5433 (backend/compose.yaml)
mise run migrate:local && mise run seed:local
mise run dev:api | dev:web | dev:admin   # :8080 / :3000 / :3001
mise run fmt              # fmt:backend + fmt:frontend (write)
mise run lock:backend     # cargo generate-lockfile
mise run cache:doctor | cache:stats | cache:clean   # kache Rust compile cache
mise run wt:new <type>/<scope>-<slug> | wt:rm <branch> | wt:ls   # task worktrees (TQ-10)
# deploy:* and migrate:production exist but are ORCHESTRATOR ONLY (L5)
```

Raw commands:

```bash
# Rust (from backend/)
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                 # needs Postgres: docker compose up -d (DATABASE_URL=postgres://postgres:postgres@localhost:5433/superhost)
cargo run -p superhost-api             # :8080
cargo run -p superhost --bin migrate
cargo run -p superhost --bin seed

# JS (from frontend/)
pnpm install
pnpm typecheck && pnpm lint && pnpm format && pnpm test && pnpm build
pnpm --filter @superhost/web dev       # :3000
pnpm --filter @superhost/admin dev     # :3001
pnpm --filter @superhost/admin auth:migrate
pnpm --filter @superhost/admin seed:auth
```

If a command or `mise` task is missing and your lane owns the config, add it; otherwise request it.

## 4. File ownership

| Path | Lane |
|---|---|
| `backend/**` (except `backend/.vercel/`) | **L2** |
| `frontend/package.json`, `pnpm-workspace.yaml`, `tsconfig.base.json`, `.oxlintrc.json`, `.oxfmtrc.json` | **L1** |
| `frontend/packages/**` | **L1** (L3 may request changes; L1 or orchestrator applies) |
| `frontend/apps/web/**` (except `.vercel/`) | **L1** |
| `frontend/apps/admin/**` (except `.vercel/`) | **L3** |
| `frontend/pnpm-lock.yaml` | L1 until FE-05 is done, then L3 (only via `pnpm install` of plan-listed deps) |
| `docs/reviews/**` | **L4** |
| `docs/status/<lane>.md`, `docs/status/requests-<lane>.md` | that lane |
| `README.md`, `AGENTS.md`, `docs/development-plan.md`, `docs/contracts/**`, `docs/tasks.json`, `.gitignore` | orchestrator only |
| *(L7)* `.husky/pre-push`, `scripts/merge.sh`, `scripts/test-tooling.sh` (the gate's regression checks), the `pr:merge` task in `mise.toml` | **L7** (PR-02 and its follow-up; the rest of `.husky/**` and `scripts/**` stays L6) |
| *(L6+)* `.husky/**`, `scripts/**`, `.github/workflows/**`, `.github/dependabot.yml`, `backend/rustfmt.toml`, `backend/clippy.toml`, `backend/Cargo.toml` `[workspace.lints]`, `frontend/.lintstagedrc.json`, `frontend/commitlint.config.mjs`, lint/format config and scripts in `frontend/package.json` | **L6** (task paths in `docs/tasks.json`) |
| *(L6+)* `mise.toml`, `mise.local.toml` is never committed | **L6** (`TQ-07`, `TQ-08`, `TQ-10`; `TQ-04` edits `setup:hooks` only) |
| *(L6+)* `scripts/worktree.sh` | **L6** (`TQ-10`) |
| *(L6+)* `frontend/pnpm-workspace.yaml` (`virtualStoreType`, `catalog:`), catalog references in workspace `package.json` files | **L6** (`TQ-09`; later tasks add catalog entries only for versions shared by two or more packages) |
| *(L6+)* `.github/pull_request_template.md`, `CONTRIBUTING.md` | **L7** |
| *(L6+)* GitHub repo merge settings, merging PRs (`mise run pr:merge`) | orchestrator only |
| *(L8+, incl. L10 `EB-*`, L11 `GE-*`, L12 `UX-*`/`SEC-*`, L13 `NT-*` and L14 `MS-*`, `FN-*`, `UT-*`, `AN-*`, `PR-10`/`PR-11`)* any path | the task whose `paths` list it, on that task's branch; contract edits only when the task lists `docs/contracts/<file>` and the orchestrator approves on the PR |
| Vercel projects, env vars, production DB migrate/seed | **L5** (orchestrator) |

Never touch another lane's paths, even to "fix" something. Never delete or modify any `.vercel/` directory.

## 5. Work loop — L1–L5 only (direct on `main`, no PRs)

1. **Claim:** set your task to `in_progress` in `docs/status/<lane>.md` (table: id | status | note).
2. **Implement** only your task's `paths`.
3. **Verify:** run the lane checks (§3) — all green.
4. **Self-review your diff:** `git diff -- <your paths>`. Look for secrets, missing org filters/authz, contract drift, dead code.
5. **Commit:** stage explicit paths only, one command:
   `git add <path> <path> && git commit -m "[<TASK-ID>] <title>"`
   - Never `git add -A`, `git add .`, `git commit -a`.
   - Never `git stash`, `git reset`, `git checkout -- <path>` on others' files, `git clean`, `git rebase`, `git push --force`, or amend others' commits.
   - If `.git/index.lock` exists, wait 3 s and retry (another agent is committing). Do not delete it unless it is older than 2 minutes.
   - Do not push; the orchestrator pushes.
6. **Status:** set `review`; L4 reviews and writes `docs/reviews/<TASK-ID>.md` with `BLOCKER` / `SHOULD` / `NIT` items. Fix every `BLOCKER` in a follow-up commit `[<TASK-ID>] review fixes`, then set `done` only after L4 marks the review `PASS`.
7. **Blocked?** Write `BLOCKED: <dependency> — <who>` in your status file and pick the next unblocked task in your lane.

## 6. Definition of Done

- All acceptance criteria in the task card are met.
- Rust: fmt, clippy `-D warnings`, tests (including the negative/authz cases the task lists) pass.
- JS: typecheck, lint, format, build pass; UI renders at 360px and 1440px without horizontal scroll.
- Matches the contracts exactly (paths, field names, status codes, enum strings, tokens).
- Authorization is server-side; org scoping on every query; secrets gated.
- Accessibility per `design-tokens.md` §4 (labels, focus, contrast, 44px targets).
- No secrets, tokens, real personal data or `.env*` files committed (only `.env.example` with empty values).
- Status file updated; L4 review `PASS`.

## 7. Forbidden

- Running `vercel` CLI commands (deploy, env, link, pull) or Vercel MCP write tools — orchestrator only.
- Committing secrets, `.env*` (other than `.env.example`), `.vercel/`, `target/`, `node_modules/`.
- Editing contracts, other lanes' files, or `.vercel/` directories.
- Adding dependencies the plan does not list.
- Writing to the `public` schema from Rust; reading it outside the `seed` bin.
- Trusting roles/org from a JWT or the client; skipping `org_id` filters.
- Returning `wifiPassword`/`doorCode` to a caller not allowed by `data-model.md` §7, or logging them. Returning anything outside the `data-model.md` §9.5 allow-list from `/v1/public/*` or `/v1/guest/*` (vault fields, notes, unpublished properties, other guests' bookings).
- Pointing any `*.ebaarhomes.com` DNS record at a third-party host (the session cookie is scoped to `.ebaarhomes.com`); adding CORS to the auth handler (the website uses the same-origin proxy).
- Logging, storing or returning one-time codes or provider secrets; putting Plunk/AppStract keys in env vars or client code (`providers.md` §0).
- Calling the Rust API from browser code (sole exception: the chat WebSocket of §2.8); exposing `SUPERHOST_API_URL`, `WEB_SERVICE_TOKEN` or a socket URL as `NEXT_PUBLIC_*`.
- Storing or logging IP addresses or user agents, analytics cookies or `localStorage` ids, third-party analytics or trackers; storing booking refs or review tokens in analytics paths; putting a ticket or token in a URL (L11). **One carve-out:** the emailed review link may carry its token in the **website** path `/reviews/<token>` (`providers.md` §8.1); that page sends `Referrer-Policy: no-referrer`, the analytics beacon reports it as `/reviews`, and the token goes to the API only in a POST body (`api.md` §25.2), never in an API path or query. Sending the raw client IP to the API for chat (the web sends only the salted `X-Chat-Client` hash, `api.md` §21.2). Creating refunds from the admin or the API (refunds are issued in the Paystack dashboard and only recorded, `data-model.md` §10.6).
- `box-shadow`, gradients (except the calendar block hatching), stock photos, channel logos.
- Disabling a failing test, `#[allow(clippy::…)]` without a comment, `any` in shared types, `// @ts-ignore`.
- Running migrations or seeds against the production database (L5 only).
- *(L13)* Sending a message to a provider outside `features/notifications/dispatch.rs` (and the provider `test` routes); routing around `routing::plan`; falling back to a second provider after a timeout, a 5xx, an asynchronous report or an opt-out (`providers.md` §13.3).
- *(L13)* Calling OneSignal `login`, aliases, tags, `addEmail`/`addSms` or its prompts from the browser; enabling email click tracking or SMS `track_link`; adding any DNS record that makes a `*.ebaarhomes.com` host serve OneSignal content (only SPF/DKIM/DMARC records for mail).
- *(L13)* Storing, logging or returning an unmasked phone number or email in delivery records, webhook payload rows or logs; storing webhook bodies beyond the allow-lists of `providers.md` §11.6 and §12.3; putting codes, tokens, addresses or amounts in push texts.
- *(L13)* Importing `libphonenumber-js` outside `packages/validation` and `packages/ui`; a native `<input type="tel">` without `PhoneInput` in a form that takes a phone number.
- Features outside your task card.
- Never show another user's session IP or device (own sessions only; `data-model.md` §9.1).

## 8. Lane notes

- **L1** — Packages first (brand, ui, validation) so L3 can start; then the homepage. Validation schemas mirror `api.md` request bodies exactly (camelCase, enums, limits) and export inferred types.
- **L2** — Build `auth` + `Actor` + `audit` + `calendar_guard` before features. Write the negative tests first: forged/expired/wrong-aud token, wrong org (404), wrong role (403), overlap (409), cleaner secret visibility. Tests use `StaticJwks` and an Ed25519 key generated in the test.
- **L3** — Start with Better Auth + `lib/api.ts` + onboarding + shell, then screens. Every screen handles empty, loading (`loading.tsx`), error (`error.tsx`) and forbidden states. Until the API runs locally, stub from `api.md` examples behind `lib/api.ts` only.
- **L4** — Review against contracts and AGENTS.md, not taste. Each review file: verdict `PASS`/`CHANGES`, then items `BLOCKER`/`SHOULD`/`NIT` with file:line. Priority: authz/org scoping, secrets, contract drift, overlap logic, accessibility, design tokens.
- **L5** — Owns env, migrations on Neon, deploy order, seed and the demo script (`development-plan.md` §10).
- **L10** — Ebaar Homes pivot (`development-plan.md` §13, tasks `EB-01..EB-18`). Contracts are already amended for it (`data-model.md` §9, `api.md` §15–§20, `providers.md`, `design-tokens.md`); build to them, do not re-edit them. Follow the full-circle reference files named in `providers.md` for the connectors, the internal OTP route and the Better Auth plugin wiring. Write negative tests first: wrong issuer, another guest's booking, forbidden public fields, OTP rate limits, expired holds. `EB-16` is orchestrator only.
- **L11** — Guest engagement (`development-plan.md` §14, tasks `GE-01..GE-24`, waves in §14.11). Contracts are amended by GE-00 (`data-model.md` §10, `api.md` §21–§30, `providers.md` §8–§10, `design-tokens.md` §8); build to them. Only `GE-02` adds migrations (0018, 0019); a later schema need is a request. New role **`support`** (`data-model.md` §10.8): match it explicitly, never with a wildcard arm; it never sees vault secrets, guests, analytics, team, audit or integrations. Write negative tests first: wrong caller token (cron, web service), another visitor's conversation, a guest-linked conversation without that guest's login, escalation digests past the hourly gate and the daily SMS cap, support on forbidden routes, used/expired review links, restriction evasion by a new account, GPC and bot drops, no IP/UA/token in logs. Jobs are idempotent, leased and bounded (10 s budget); never rely on in-process timers. Website copy comes verbatim from `design-tokens.md` §8; invent no facts. Shared append-only lists and file ordering: §14.11. `GE-24` is orchestrator only.
- **L12** — Admin and account UI fixes (tasks `UX-01..UX-05`, `SEC-01..SEC-03`). Every UI task checks 360 px and 1440 px in a browser and records the numbers in the PR body. Use only seeded local data or your own test account, never a real guest's or production data; do not change any production setting.

- **L13** — Notifications, integrations and phone input (`development-plan.md` §16, tasks `NT-00..NT-16`, waves in §16.14). Contracts are amended by NT-00 (`providers.md` §11–§14, `data-model.md` §12, `api.md` §32, `design-tokens.md` §9); build to them. Only `NT-02` adds migrations (0021, 0022). Every send goes through `routing::plan` and `dispatch` (`providers.md` §13); Ghana numbers stay on AppStract unless the owner switches them; non-Ghana SMS only through OneSignal behind the owner's switches and caps; RCS vs SMS is OneSignal's choice and is only recorded. Write negative tests first: forged, stale or replayed webhook signatures and tokens, events for unknown or foreign messages, fallback after an ambiguous error or an opt-out (must not happen), international caps and switches, support/cleaner/maintenance on every settings and log route, another user's feed rows and push subscriptions, unmasked numbers or bodies in rows and logs. Phone numbers cross every boundary as E.164 only. UI cards check 360 px and 1440 px in a browser and record it in the PR body. `NT-16` is orchestrator only.

- **L14** — Admin operations, finance and utilities (`development-plan.md` §17; waves in §17.2). Contracts are amended by FN-00 (`data-model.md` §9.1 and §13, `api.md` §33–§34, `design-tokens.md` §8.8–§8.9 and §10); build to them. Write negative tests first: S, C and X get `403` on every `/v1/expenses*` route and on `/v1/analytics/finance`; a foreign-org property or ticket gets `404`; currency is never summed (every total is per currency). Only UT-01 adds a Rust migration (0023, after NT-02's 0021 and 0022); FN-09 is orchestrator only. Legal copy (`design-tokens.md` §10.5–§10.6) is written by PR-10 and PR-11 and approved by the orchestrator on those PRs.

## 9. From L6 onward: branch + PR workflow and conventional commits

Applies to every task in lanes **L6–L13** (`TQ-*`, `PR-*`, `QA-*`, `OP-*`, `NX-*`, `EB-*`, `GE-*`, `UX-*`, `SEC-*`, `NT-*`, `MS-*`, `FN-*`, `UT-*`, `AN-*`, `PR-10+`). Lane L14 follows this section too. Nothing here applies to L1–L5 tasks still in flight; they keep §5. No L6+ work starts until `DP-04` is `done`.

**Agents.** Coders: Claude Code `claude-haiku-5-5`, effort `xhigh`. Reviewer: a **fresh** Claude Code run on `claude-opus-5-5`, effort `medium` (never the author's session). Orchestrator: merges through the merge gate (`mise run pr:merge`) and deploys. Branch protection is unavailable on this plan (HTTP 403; see CONTRIBUTING.md).

**Conventional Commits** (enforced by commitlint from `TQ-04`, and in CI from `TQ-06`):
- Header `<type>(<scope>): <subject>`, ≤ 100 chars, imperative, lower-case subject, no trailing period. Scope optional; if present it must be one of: `web`, `admin`, `ui`, `brand`, `validation`, `api`, `backend`, `db`, `auth`, `infra`, `docs`, `plan`, `deps`, `ci` (`plan` = `docs/development-plan.md`, `docs/tasks.json`, `AGENTS.md`).
- Types (`@commitlint/config-conventional`): `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`. Breaking change: `!` after the scope plus a `BREAKING CHANGE:` footer.
- Every commit and the PR title follow it. The PR title also ends with the task id: `feat(admin): owner occupancy report (NX-04)`. The squash commit on `main` is the PR title.

**Branches.** `feat/<scope>-<slug>`, `fix/<scope>-<slug>`, `chore/<scope>-<slug>` (also `docs/…`, `ci/…`, `test/…`, `refactor/…` matching the type), from up-to-date `origin/main`, e.g. `feat/admin-owner-reports`. One task per branch, one branch per PR. Work in your own worktree so agents never share an index:
`mise run wt:new feat/<scope>-<slug>` (= `scripts/worktree.sh new …`, from `TQ-10`) → `../parbe-<scope>-<slug>`, from fresh `origin/main`, with env files copied, toolchains, deps and hooks installed. Before `TQ-10`: `git fetch origin && git worktree add ../parbe-<scope>-<slug> -b feat/<scope>-<slug> origin/main`, then `mise trust && mise install && mise run install && mise run setup:hooks` there. Remove it after merge with `mise run wt:rm <branch>`.

**Build cache & worktrees.**
- One `target/` per worktree. Never set or share `CARGO_TARGET_DIR`, never symlink `target/` or `node_modules/` between worktrees. Rust compiles through kache (`RUSTC_WRAPPER = "kache"` in `mise.toml [env]`, budget `KACHE_MAX_SIZE`), so a second worktree restores matching outputs instead of recompiling. Never run `kache init` (it installs global shims). `mise run cache:doctor` verifies a worktree; `cache:stats` shows hits; `cache:clean` evicts to the budget.
- pnpm uses `virtualStoreType: project` (the global store breaks Next 16 Turbopack), but packages still come from the machine-wide store, so `mise run install` in a new worktree does not re-download. Versions shared by two or more packages live in the `catalog:` in `frontend/pnpm-workspace.yaml`; a single-use dependency takes its exact version in its own `package.json` (Dependabot moves that specifier).
- `wt:new` never copies env files from another checkout. It writes a local-only admin env file for that worktree (local Postgres `127.0.0.1:5433`, a fresh random `BETTER_AUTH_SECRET`, localhost origins; see `scripts/worktree.sh`). `BLOB_READ_WRITE_TOKEN` is not set: add it by hand only if you must test uploads. Never copy, link or create `.vercel/` in a worktree; never commit env files.
- Values pulled from Vercel (`vercel env pull`) are production values and live only in `*.env.production.local` files in the main checkout, which `next dev` does not read. Never rename them to `.env.local`. Local database tasks refuse any non-loopback `DATABASE_URL`.
- Run `mise` through the worktree's own `mise.toml` (`mise trust` once per worktree). Everything goes through `mise run` so local == CI.
- Shared machine resources: the local Postgres on `:5433` is shared by all worktrees (`sqlx::test` makes a database per test, so tests are safe in parallel); dev servers use fixed ports (`:8080`, `:3000`, `:3001`) — run `dev:*` in one worktree at a time.

**Loop.**
1. **Claim:** `docs/status/<lane>.md` row → `in_progress`, branch name.
2. **Implement** only the task's `paths`; small diffs. Contract changes only if the task lists the contract file, in the same PR, called out in the PR body.
3. **Verify:** the `mise run` checks for what you touched (§3). The full CI runs on GitHub, not on your machine.
4. **Commit** with explicit paths (`git add <paths> && git commit -m "feat(admin): …"`); hooks run. Never `--no-verify`.
5. **Push and open the PR:** `git push -u origin <branch>` then `gh pr create --base main --title "<conventional title> (<TASK-ID>)" --body-file <filled copy of .github/pull_request_template.md>`; the body covers: what, why, task id, how tested, screenshots (UI at 360 px and 1440 px), risk, rollback, contract changes. The run that starts when a non-draft PR opens covers the first head. Wait for it to conclude `success` (`gh run watch <run-id>`). Do not end your turn until it has. After any later push, start one with `gh workflow run ci.yml --ref <branch>` and wait the same way.
6. **Review:** a fresh `claude-opus-5-5` (`medium`) run reads the diff against the task card, contracts and this file, and posts one PR review comment (`gh pr review <n> --comment --body-file …`) headed `VERDICT: PASS` or `VERDICT: CHANGES`, then a line `Reviewed head: <full head SHA>` (all 40 characters; a prefix does not count), then `BLOCKER` / `SHOULD` / `NIT` items with file:line. Same priorities as L4.
7. **Fix:** push new commits (no amend/force after review starts); every `BLOCKER` fixed or answered; then start a new CI run on the new head (`gh workflow run ci.yml --ref <branch>`) and wait for it to pass, and a **new** reviewer run on the new head SHA.
8. **Merge:** only the orchestrator, with `SUPERHOST_ORCHESTRATOR=1`: `mise run pr:merge -- <n>`. It runs the merge gate (`scripts/merge.sh`): the newest CI run for the head concluded `success`, the latest verdict that names the full head SHA is `PASS`, and the title passes commitlint. Then it runs `gh pr merge --squash --delete-branch --match-head-commit <head>`. Authors never merge. Status row → `done` with the PR link.

**Rules.**
- Max **4** open PRs at once across all agents; do not open a fifth — pick up review fixes instead.
- Keep your branch current with `git rebase origin/main` on **your own branch only**; push with `git push --force-with-lease` only before review starts. Never force-push `main` or anyone else's branch; never rebase shared branches.
- `main` red → stop opening PRs; the next task is fixing `main`.
- No direct commits to `main` from L6+. Branch protection is unavailable on this plan, so the `pre-push` hook refuses every push whose remote ref is `main`. Only the orchestrator pushes `main`, with `SUPERHOST_ORCHESTRATOR=1`.
- CI is GitHub Actions (`.github/workflows/ci.yml`). A pull request runs the check and test jobs of frontend and backend (`frontend.yml`, `backend.yml`), plus commits, when it opens or leaves draft. A merge to `main` runs only the build jobs (frontend build, backend build). Each side runs only when its code changed: the frontend jobs for `frontend/`, the backend jobs for `backend/` and `scripts/guard.sh`, both for `mise.toml`, `scripts/ci.sh` and `ci.yml`; a docs-only change runs only commits. Someone starts a run by hand after a push: `gh workflow run ci.yml --ref <branch>`. A push to a branch starts no run, because runs are billed.
- Dependencies: the latest release of the packages `development-plan.md` §3 lists (or your task card names); a package the plan does not list is a request.
- §2 architecture rules, §6 Definition of Done and the rest of §7 still apply.

**Commands (once the L6 tasks land).**

```bash
mise run wt:new feat/<scope>-<slug>  # new task worktree from origin/main (TQ-10); wt:rm <branch> after merge
scripts/ci.sh [dir] [js-check|js-test|js-build|rust-check|rust-test|rust-build|all]    # the mise tasks the CI jobs run; one PASS/FAIL line per step (GitHub runs it; run it locally only on request)
mise run fmt                          # cargo fmt --all + oxfmt write
cd frontend && pnpm lint:fix          # oxlint --fix
cd backend && cargo clippy --workspace --all-targets --fix --allow-dirty -- -D warnings
mise run cache:doctor                 # kache active for this worktree
cd frontend && pnpm exec commitlint --from origin/main --to HEAD   # check your branch's commits
cd frontend && pnpm e2e              # Playwright smoke (after QA-01)
```
