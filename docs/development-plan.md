# Ebaar Homes — Development Plan (codebase `superhost`)

> **Notifications (2026-12-02):** §16 plans lane L13 (OneSignal, delivery tracking, in-app and push, phone input) and wins over §1–§15 where they differ.
>
> **Guest engagement (2026-12-01):** §14 plans lane L11 and wins over §1–§13 where they differ.
>
> **Pivot (2026-11-27):** SuperHost, a host-operations SaaS, became **Ebaar Homes Limited**, one company renting its own short-let homes, with a guest booking website and the admin portal as its back office. §13 is the plan for that pivot (lane L10) and wins where it differs from §1–§12. §1–§12 remain the record of how v1 was built.

Repo: this repository · branch `main` · gate-based lanes (L1–L5 direct on `main`; L6–L9 after L5 via branches + PRs, see §12). Contracts in `docs/contracts/` are frozen at G0; from L8 a task may amend them in its own PR with orchestrator approval.

## 1. Scope

**In v1:** marketing homepage (`apps/web`); host portal (`apps/admin`) with Better Auth email+password sign-up/sign-in, personal org on first sign-up, team invites and roles; properties with property info + vault (secrets gated); channel listings; reservations; manual blocks; availability calendar with DB-enforced no-overlap; iCal import ("sync now") and export feed; turnover cleaning auto-created on check-out, checklists, assignment, photos; maintenance tickets with priority/status/assignee/vendor/cost/photos/comments; file uploads to Vercel Blob; dashboard; audit log; demo seed.

**Not in v1:** mobile app, channel APIs (Airbnb/Vrbo partner APIs), scheduled/automatic iCal sync (manual "sync now" only), payments/billing, guest messaging, email sending (invites are "sign up with this email"), dark mode, i18n, pricing engine, owner statements, SSO/social login, preview-deployment auth (production URLs only).

**Done =** the demo script in §10 runs unaided on the production URLs.

**Pivot (L10, §13):** rebrand to Ebaar Homes, guest booking website with guest accounts (password, email code, SMS code), booking requests confirmed by staff, Plunk + AppStract SMS notifications, admin fluid layout, calendar redesign, new palette. Payment stays offline (shape reserved).

**Guest engagement (L11, §14):** support role, guest list with stats and restrictions, reviews and badges, website chat with a bot and staff inbox (WebSocket + polling), scheduled jobs (Vercel Schedules), refunds recorded from Paystack (issued in the Paystack dashboard) and abandoned payments, first-party analytics, About / Experiences / Corporate pages.

**After v1 (L6–L9, §12):** tooling and quality gates, PR workflow, then increments that lift some "not in v1" items: scheduled iCal sync, invite emails, owner reports, guest house manual, in-app notifications, E2E smoke, observability.

## 2. Target tree

```
parbe/
├── README.md  AGENTS.md  .gitignore
├── CONTRIBUTING.md                  # L7
├── .husky/{pre-commit,commit-msg}   # L6 (hooks installed by frontend `prepare`)
├── .github/{workflows/ci.yml,pull_request_template.md,dependabot.yml}   # L6/L7/L8
├── scripts/ci.sh                    # L6: local runner = CI steps
├── docs/
│   ├── development-plan.md  tasks.json
│   ├── design/DESIGN.md
│   ├── contracts/{data-model,api,design-tokens}.md
│   ├── status/<lane>.md            # L1..L5 status tables, requests-<lane>.md
│   └── reviews/<task-id>.md        # L4 output
├── backend/                         # Vercel project superhost-api (root dir = backend)
│   ├── .vercel/                     # keep; never delete or commit
│   ├── Cargo.toml  Cargo.lock  rust-toolchain.toml  .env.example
│   ├── Dockerfile.vercel  vercel.json  .dockerignore  compose.yaml   # compose: local postgres:17 for tests
│   └── crates/
│       ├── api/                     # bin superhost-api
│       │   ├── src/{main,lib,error,settings,logging}.rs
│       │   └── tests/{health,envelope}.rs
│       ├── domain/                  # superhost-domain
│       │   └── src/{lib,ids,pagination,error,money,dates}.rs
│       └── superhost/               # superhost (domain + features)
│           ├── migrations/0001_init.sql … 0006_uploads_audit.sql
│           ├── src/
│           │   ├── lib.rs  config.rs  state.rs  db.rs  error.rs  router.rs
│           │   ├── auth/{mod,jwks,verifier,extractor}.rs       # JWT verify + Actor extractor
│           │   ├── authz.rs                                     # role helpers, visibility rules
│           │   ├── audit.rs                                     # write_audit(tx, …) + redaction
│           │   ├── calendar_guard.rs                            # property lock + cross-table overlap
│           │   ├── bin/{migrate,seed}.rs
│           │   └── features/
│           │       ├── identity/     # /me, /onboarding
│           │       ├── orgs/         # /org, members, invitations
│           │       ├── properties/   # + checklist
│           │       ├── listings/
│           │       ├── reservations/
│           │       ├── blocks/
│           │       ├── availability/
│           │       ├── ical/         # parse.rs, write.rs, fetch.rs, sync + public export routes
│           │       ├── cleaning/
│           │       ├── maintenance/
│           │       ├── uploads/
│           │       ├── dashboard/
│           │       └── audit_log/
│           │         each: {mod,routes,service,repo,dto,error}.rs
│           └── tests/{auth,orgs,properties,calendar,ical,cleaning,maintenance,uploads,dashboard}.rs
│               tests/fixtures/{airbnb.ics,vrbo.ics}
└── frontend/                        # pnpm workspace
    ├── package.json  pnpm-workspace.yaml  pnpm-lock.yaml  tsconfig.base.json  .oxlintrc.json  .oxfmtrc.json
    ├── packages/
    │   ├── brand/      src/{index.ts,logo.tsx,mark.tsx,fonts.ts,tokens.css,base.css}
    │   ├── ui/         src/{index.ts,cn.ts,button.tsx,card.tsx,tag.tsx,status-pill.tsx,mono-label.tsx,
    │   │               display-heading.tsx,section-heading.tsx,field.tsx,input.tsx,textarea.tsx,select.tsx,
    │   │               checkbox.tsx,switch.tsx,dialog.tsx,sheet.tsx,tabs.tsx,table.tsx,toast.tsx,
    │   │               accordion.tsx,menu.tsx,empty-state.tsx}
    │   └── validation/ src/{index.ts,common.ts,org.ts,properties.ts,listings.ts,reservations.ts,blocks.ts,
    │                   cleaning.ts,maintenance.ts,uploads.ts,dashboard.ts,errors.ts}  + src/*.test.ts
    └── apps/
        ├── web/        # Vercel superhost-web, port 3000
        │   ├── .vercel/ (keep)
        │   ├── app/{layout.tsx,page.tsx,opengraph-image.tsx,icon.tsx,globals.css,not-found.tsx}
        │   ├── features/marketing/{components/*,content.ts,index.ts}
        │   └── lib/env.ts
        └── admin/      # Vercel superhost-admin, port 3001
            ├── .vercel/ (keep)
            ├── proxy.ts                                   # Next 16 (formerly middleware): cookie gate
            ├── scripts/seed-auth.ts                       # signs up demo users via HTTP
            ├── app/
            │   ├── layout.tsx  globals.css  icon.tsx
            │   ├── api/auth/[...all]/route.ts             # Better Auth handler
            │   ├── api/uploads/route.ts                   # @vercel/blob/client handleUpload
            │   ├── (auth)/{sign-in,sign-up}/page.tsx
            │   ├── onboarding/page.tsx                    # calls POST /v1/onboarding, sets org cookie
            │   └── (app)/
            │       ├── layout.tsx                         # session + /v1/me, shell
            │       ├── dashboard/page.tsx
            │       ├── properties/{page.tsx,new/page.tsx,[id]/page.tsx,[id]/edit/page.tsx}
            │       ├── listings/{page.tsx,[id]/page.tsx}
            │       ├── calendar/page.tsx
            │       ├── reservations/{page.tsx,new/page.tsx,[id]/page.tsx}
            │       ├── cleaning/{page.tsx,[id]/page.tsx}
            │       ├── maintenance/{page.tsx,new/page.tsx,[id]/page.tsx}
            │       ├── team/page.tsx
            │       ├── audit/page.tsx
            │       └── settings/page.tsx
            ├── features/<feature>/{components/,actions.ts,queries.ts,index.ts}
            │   features: auth, shell, dashboard, properties, listings, calendar, reservations,
            │             cleaning, maintenance, uploads, team, audit, settings
            └── lib/{auth.ts,auth-client.ts,api.ts,org.ts,env.ts,dates.ts,money.ts}
```

## 3. Stack (latest releases)

**Versioning policy.** Every library tracks its latest release. The versions in §3.1–§3.3 are the snapshot this plan was written against, not requirements, so a routine update does not change the plan. Dependabot proposes the updates (`.github/dependabot.yml`, OP-02). TypeScript stays below 7 (§3.1): that is a compatibility limit, not a pin. A library the plan does not list is a request.

### 3.1 Frontend (`frontend/`, Node 26, pnpm 12.16.1)

| Package | Version | Where |
|---|---|---|
| next | 16.4.6 | web, admin |
| react / react-dom | 19.3.1 | web, admin, ui, brand (peer) |
| typescript | 6.0.3 | root. Not 7.x: 7.0.2 ships no stable JavaScript API (`require('typescript')` has no `createProgram`), and `next build` (Next 16.4.6) type-checks through that API. Revisit when a stable 7.x API ships and Next supports it. TS 6 defaults `types` to `[]`, so `frontend/tsconfig.base.json` sets `"types": ["node"]` |
| tailwindcss / @tailwindcss/postcss | 4.3.5 | web, admin |
| @base-ui/react | 1.9.0 | ui |
| motion | 14.14.0 | web (admin: dialogs/sheets only if needed) |
| lucide-react | 1.81.0 | ui, web, admin |
| clsx / tailwind-merge | 2.1.1 / 3.7.1 | ui |
| zod | 4.6.7 | validation, admin |
| react-hook-form | 7.92.0 | admin |
| @hookform/resolvers | 7.0.9 | admin |
| better-auth | 1.7.28 | admin |
| auth (Better Auth CLI) | 1.7.28 | admin devDep (`auth migrate`); replaces deprecated `@better-auth/cli` |
| pg / @types/pg | 8.23.1 / 8.23.1 | admin |
| @vercel/blob | 2.9.0 | admin |
| server-only | 0.0.1 | admin |
| @types/node / @types/react / @types/react-dom | 26.6.11 / 19.3.3 / 19.3.0 | dev |
| oxlint / oxfmt | 1.95.0 / 0.80.0 | root dev |

Workspace packages: `@superhost/web`, `@superhost/admin`, `@superhost/brand`, `@superhost/ui`, `@superhost/validation` (all `"private": true`, consumed as TS source via `transpilePackages`). No TanStack Query, no Zustand, no Turbo. Tests: `node --test` with native TS type stripping (Node 26) for `packages/validation`.

**Catalog rule.** A version used by two or more workspace packages lives in the `catalog:` of `frontend/pnpm-workspace.yaml`. A dependency used by one package takes its exact version in that package's `package.json`, and Dependabot moves that specifier. `overrides` are only for patched transitive dependencies.

### 3.2 Backend (`backend/`, Rust edition 2024, cargo 1.99, `rust-version = "1.99"`)

| Crate | Version / features |
|---|---|
| axum | `=0.8.9` (feature `ws` from GE-09, §14.7) |
| tokio | `1.54.1` (macros, net, rt-multi-thread, signal, time) |
| tower / tower-http | `0.5.3` / `0.7.1` (catch-panic, cors, trace, timeout) |
| sqlx | `0.9.1`, default-features off: postgres, runtime-tokio, tls-rustls, macros, migrate, time, uuid, json — **runtime `query_as::<_, T>()` only**, no `query!` macros (no DB at build) |
| serde / serde_json | `1.0.229` / `1.0.154` |
| thiserror | `2.0.21` |
| tracing / tracing-subscriber | `0.1.44` / `0.3.23` (env-filter, json) |
| jsonwebtoken | `12.0.0`, features `["rust_crypto"]` (EdDSA via ed25519-dalek; `DecodingKey::from_jwk`) |
| reqwest | `0.13.5`, default-features off, features `["rustls", "json"]` (JWKS + iCal fetch) |
| uuid | `1.29.3` (v4, serde) |
| time | `0.3.55` (serde, macros, formatting, parsing) — **`time`, not `chrono`** (matches sqlx feature) |
| base64 | `0.23.1` (cursor encoding) |
| iCal | **hand-written** parser/writer in `features/ical/` (≈200 lines, fixture-tested). `icalendar 0.17.17` rejected: we need only VEVENT dates/UID/SUMMARY and full control of folding/escaping |

Dev: `tokio` test macros, `sqlx::test` against local Postgres 17 (`backend/compose.yaml`) or `TEST_DATABASE_URL`, `tower::ServiceExt::oneshot` for router tests, `ed25519-dalek` keypair in tests to mint JWTs (verifier takes a `JwksSource` trait: `HttpJwks` in prod, `StaticJwks` in tests).

Crate names: `superhost-api` (bin + lib), `superhost`, `superhost-domain`. Workspace lints: `unsafe_code = "forbid"`; clippy `-D warnings`. Release profile `panic = "unwind"`.

### 3.3 Tooling and CI (L6+; verified with `npm view` / GitHub releases on 2026-11-27, each ≥ 2 weeks old)

| Tool | Version | Where / config |
|---|---|---|
| mise | ≥ 2026.11.7 (`min_version`) | root `mise.toml` — the single entry point for toolchains and tasks, locally and in CI (TQ-07) |
| node / pnpm (via mise) | 26.13.1 / 12.16.1 | `mise.toml` `[tools]`; `frontend/package.json` `packageManager: pnpm@12.16.1` |
| rust (via mise) | 1.99.1, profile minimal, components rustfmt + clippy | `mise.toml` `[tools]` and `backend/rust-toolchain.toml` (must match: mise's `RUSTUP_TOOLCHAIN` overrides the file) |
| kache | 2.1.1 (`github:kunobi-ninja/kache`; 2.2.0+ are < 2 weeks old) | `mise.toml` `[env] RUSTC_WRAPPER = "kache"`, `KACHE_MAX_SIZE = "20GiB"`; tasks `cache:doctor/stats/clean` (TQ-08) |
| pnpm store | `virtualStoreType: project` + `catalog:` (shared versions only) | `frontend/pnpm-workspace.yaml`. The global store breaks Next 16 Turbopack (vercel/next.js#93556). Packages still come from the machine-wide store, so a new worktree installs without downloading |
| react-day-picker | 10.0.2 (published 2026-09-30; deps `date-fns ^4.1.0`, `@date-fns/tz ^1.4.1` resolved transitively) | `packages/ui` only, exact pin in `packages/ui/package.json` (EB-02); see design-tokens.md §5.2 |
| aes-gcm (crate) | `=0.10.3`, features `aes`, `alloc`, `getrandom` | `superhost` crate, provider secret encryption (EB-05) |
| oxlint | 1.95.0 (unchanged) | `frontend/.oxlintrc.json` — plugins `eslint, typescript, react, react-perf, jsx-a11y, nextjs, import, unicorn, oxc`; categories `correctness` + `suspicious` = error, `perf` = warn; `sort-imports` for named members (declaration order is oxfmt's); lint script `oxlint --deny-warnings` |
| oxfmt | 0.80.0 (unchanged) | `frontend/.oxfmtrc.json` — JS/TS/JSON/CSS (Markdown excluded); printWidth 100, double quotes, trailing commas, LF, `sortPackageJson: false`; `sortImports`: builtin, external, internal (`@/`, `@superhost/`), parent/sibling/index, style, unknown, with a blank line between groups, ascending and case-insensitive |
| rustfmt / clippy | toolchain 1.99.1 (`rust-toolchain.toml`, via mise) | `backend/rustfmt.toml` (stable options only: `edition = "2024"`, `max_width = 100`, `newline_style = "Unix"`, `use_field_init_shorthand = true`, `use_try_shorthand = true`); `backend/clippy.toml` (`allow-unwrap-in-tests`, `allow-expect-in-tests`); `[workspace.lints.clippy]` + `[lints] workspace = true` in every crate |
| husky | 9.1.7 | root `.husky/`; installed by `frontend/package.json` `"prepare": "cd .. && husky"` |
| lint-staged | 17.6.0 | `frontend/.lintstagedrc.json` (17.6.1/17.6.2 are < 2 weeks old) |
| @commitlint/cli / @commitlint/config-conventional | 21.2.4 / 21.2.4 | `frontend/commitlint.config.mjs` (scope enum in AGENTS.md §9) |
| @playwright/test | 1.65.0 | `frontend/playwright.config.ts`, `frontend/e2e/` (QA-01; 1.65.1 is < 2 weeks old) |
| @vercel/analytics / @vercel/speed-insights | 2.0.1 / 2.1.0 | web only (OP-01) |
| libphonenumber-js | 1.13.16 (published 2026-11-10; 1.13.17 of 2026-11-19 is < 2 weeks old on 2026-12-02) | `packages/validation` and `packages/ui` only, via the pnpm catalog, import path `libphonenumber-js/min` (NT-01, §16.9) |
| OneSignal Web SDK | v16 from `cdn.onesignal.com` (no npm package) | `apps/web` and `apps/admin` `public/OneSignalSDKWorker.js` + script loaded on opt-in (NT-10, NT-11, §16.9) |
| GitHub Actions | `actions/checkout` v7.0.1, `jdx/mise-action` v5.2.8 (`d5574b52816a478f9d4e6529a3f6ff17a8a36785`, mise 2026.11.7), `actions/cache` v6.1.0 (`55cc8345863c7cc4c66a329aec7e433d2d1c52a9`) for the pnpm store and `KACHE_CACHE_DIR` | pinned by full commit SHA with the tag in a comment; no `setup-node`, `pnpm/action-setup` or `Swatinem/rust-cache` — mise installs the toolchains, kache caches Rust |

No Turbo, no Prettier, no ESLint, no Renovate, no sccache, no shared `CARGO_TARGET_DIR`. CI Postgres: `postgres:17` service. Local Postgres: `mise run db:up` (`backend/compose.yaml`, `127.0.0.1:5433`).

## 4. Authentication

```
 Browser ──(cookie: better-auth.session_token)──► superhost-admin (Next 16)
   │                                                 │
   │ POST /api/auth/sign-up|sign-in/email            │ Better Auth (pg Pool, DATABASE_URL, public schema)
   │                                                 │ plugins: jwt() + nextCookies()
   │                                                 │
   │ any (app) page / server action ───────────────► │ auth.api.getSession()  → redirect /sign-in if null
   │                                                 │ auth.api.getToken()    → { token }  (EdDSA JWT, 15 min)
   │                                                 │
   │                                                 ├──► superhost-api  GET/POST /v1/...      (server-to-server)
   │                                                 │      Authorization: Bearer <jwt>
   │                                                 │      X-Org-Id: <cookie sh_org>
   │                                                 │
   │                                  superhost-api ─┤ verify sig via JWKS (GET admin/api/auth/jwks, cached 10m)
   │                                                 │ check iss/aud = admin origin, exp
   │                                                 │ upsert app.users(sub,email,name); load app.members role
   │ ◄──────────── HTML (RSC) ─────────────────────── │
```

Better Auth config (`apps/admin/lib/auth.ts`):
- `database: new Pool({ connectionString: process.env.DATABASE_URL })`, `secret: BETTER_AUTH_SECRET`, `baseURL: BETTER_AUTH_URL`, `emailAndPassword: { enabled: true, minPasswordLength: 10, autoSignIn: true }`, `trustedOrigins: [BETTER_AUTH_URL]`.
- `plugins: [jwt({ jwt: { issuer: BETTER_AUTH_URL, audience: BETTER_AUTH_URL, expirationTime: "15m", definePayload: ({ user }) => ({ email: user.email, name: user.name }) } }), nextCookies()]` (key pair default EdDSA/Ed25519, stored in `public.jwks`).
- Schema: `pnpm --filter @superhost/admin auth:migrate` → `auth migrate --config lib/auth.ts -y` against `DATABASE_URL_UNPOOLED`.
- `proxy.ts`: for `(app)` routes and `/onboarding`, redirect to `/sign-in` when `getSessionCookie(request)` is absent (fast path only; the real check is `getSession` in `(app)/layout.tsx`).
- After sign-up: client redirects to `/onboarding` → server calls `POST /v1/onboarding`, sets `sh_org` cookie (httpOnly, sameSite lax) to the first membership (prefer non-personal org with most recent invite acceptance, else personal), redirects `/dashboard`. `(app)/layout.tsx` calls `/v1/me`; if `sh_org` is missing or not in memberships, it resets to the first membership; no memberships → `/onboarding`.
- `lib/api.ts` (`import "server-only"`): `api<T>(path, { method, body, searchParams })` → fetch `${SUPERHOST_API_URL}${path}` with token + org header, `cache: "no-store"`; parses error envelope into `ApiError { status, code, message, details }`; `401` → redirect `/sign-in`. Server actions return `{ ok: true, data } | { ok: false, error }` for `useActionState`, and `revalidatePath` on success.

## 5. Backend design notes

- `api` crate: `build_app(state)` = `/health` + `superhost::router()` nested at `/v1`, fallback 404 envelope, `CatchPanicLayer` → 500 envelope, `TraceLayer`, `TimeoutLayer(15s)`, CORS deny-all unless `API_CORS_ORIGINS` set. Listens `0.0.0.0:$PORT` (default 8080). Graceful shutdown on SIGTERM.
- `superhost::state::AppState { db: PgPool, verifier: Arc<dyn TokenVerifier>, http: reqwest::Client, config }`. Pool: max 5 connections, acquire timeout 5 s, `DATABASE_URL_UNPOOLED` preferred (long-lived container, avoids PgBouncer prepared-statement issues), fallback `DATABASE_URL`. Missing DB/JWKS config → API still boots; `/health` reports `db: unavailable`; `/v1` returns `500 INTERNAL_ERROR` (logged once).
- Extractors: `AuthUser` (JWT only) and `Actor` (JWT + `X-Org-Id` + membership). Services take `&Actor`; routes never check roles.
- Errors: each feature `error.rs` enum → `superhost::error::AppError` → `domain::ApiError { status, code, message, details }` → envelope. `sqlx` `23P01` → `CALENDAR_CONFLICT`, `23505` → `CONFLICT`, `23503`/`23514` → `VALIDATION_ERROR`.
- Every mutating service fn: `let mut tx = db.begin()`; write; `audit::write(&mut tx, actor, action, entity, id, before, after)`; `tx.commit()`.
- Check-out → turnover: in the same tx as the status change (`cleaning::service::create_turnover(tx, …)` called from reservations service — cross-feature via service, not repo).

## 6. Uploads flow

```
Browser (admin, client component <Uploader entityType entityId>)
  1. upload(file.name, file, { access: "public", handleUploadUrl: "/api/uploads",
       clientPayload: JSON.stringify({ entityType, entityId }), multipart: file.size > 8MB })
          │
          ▼
  /api/uploads (route.ts, handleUpload)
     onBeforeGenerateToken(pathname, clientPayload):
        session = auth.api.getSession(); no session → throw
        org = cookie sh_org; validate payload with @superhost/validation
        require pathname startsWith `org/${org}/${entityType}/${entityId}/`
        return { allowedContentTypes: [jpeg,png,webp,heic,pdf], maximumSizeInBytes: 25MiB,
                 addRandomSuffix: true, tokenPayload: JSON.stringify({ orgId, entityType, entityId }) }
     onUploadCompleted: log only (not reachable on localhost; do not depend on it)
          │
          ▼  browser PUTs bytes directly to Vercel Blob (bypasses 4.5 MB function limit)
  2. resolves { url, pathname, contentType }
  3. server action recordUpload({ entityType, entityId, url, pathname, contentType, sizeBytes: file.size, originalName })
        → Rust POST /v1/uploads (authz + validation + audit) → revalidatePath
  4. failure at step 3 → server action calls del(url) to avoid orphans; shows toast.
  Delete: server action → Rust DELETE /v1/uploads/{id} → returns url → del(url).
```

Client builds pathname `org/<orgId>/<entityType>/<entityId>/<slugified-filename>`. Store is **public**: URLs are unguessable (random suffix) but not secret — never upload IDs, passports or lock-code photos; the uploader UI says so for documents.

## 7. Deploy topology

| Vercel project | Root dir | Build | URL (env `*_URL`) |
|---|---|---|---|
| `superhost-web` | `frontend/apps/web` | Next.js, install `pnpm install --frozen-lockfile` at `frontend/` | `https://superhost-web.vercel.app` |
| `superhost-admin` | `frontend/apps/admin` | Next.js | `https://superhost-admin.vercel.app` |
| `superhost-api` | `backend` | `vercel.json` `{"framework":"container"}` + `Dockerfile.vercel` (rust:1.99-bookworm build → debian:bookworm-slim + ca-certificates; `cargo build --release --locked -p superhost-api`; `PORT=80`) | `https://superhost-api.vercel.app` |

**Since 2026-11-27 (L10):** custom domains `https://ebaarhomes.com` (web, `www` → apex), `https://app.ebaarhomes.com` (admin, the auth host), `https://api.ebaarhomes.com` (API) on projects `superhost-hq`, `superhost-hq-admin`, `superhost-hq-api`; the `*.vercel.app` names are aliases only (§13.8). Actual production domains are confirmed by L5 from the Vercel projects and written into env. Neon `superhost-db` is shared by admin (Better Auth, `public`) and API (`app`). Deploy order: migrate DB (`cargo run -p superhost --bin migrate`, `auth migrate`) → api → admin → web → seed → smoke. Only the orchestrator (L5) runs `vercel` commands.

## 8. Environment matrix

| Variable | api | admin | web | Notes |
|---|:-:|:-:|:-:|---|
| `DATABASE_URL` | fallback | ✓ | – | Neon pooled; provisioned |
| `DATABASE_URL_UNPOOLED` | ✓ | migrate only | – | Neon direct; provisioned |
| `APP_ENV` | ✓ | – | – | `development` \| `preview` \| `production` |
| `BETTER_AUTH_JWKS_URL` | ✓ | – | – | `https://<admin>/api/auth/jwks` |
| `BETTER_AUTH_ISSUER` | ✓ | – | – | `https://<admin>` (= `BETTER_AUTH_URL`) |
| `BETTER_AUTH_AUDIENCE` | ✓ | – | – | `https://<admin>` |
| `API_CORS_ORIGINS` | optional | – | – | unset = deny browser origins |
| `RUST_LOG` | optional | – | – | default `info` |
| `BETTER_AUTH_SECRET` | – | ✓ | – | 32+ random bytes; `openssl rand -base64 32` |
| `BETTER_AUTH_URL` | – | ✓ | – | admin origin |
| `SUPERHOST_API_URL` | – | ✓ | – | API origin, no trailing slash |
| `BLOB_READ_WRITE_TOKEN` | – | ✓ | – | provisioned |
| `NEXT_PUBLIC_WEB_URL` | – | optional | – | link back to marketing from auth pages |
| `NEXT_PUBLIC_ADMIN_URL` | – | – | ✓ | CTAs → `${ADMIN}/sign-in`, `/sign-up` |

Local: web `:3000`, admin `:3001` (`BETTER_AUTH_URL=http://localhost:3001`), api `:8080` (`BETTER_AUTH_JWKS_URL=http://localhost:3001/api/auth/jwks`). `.env.example` files list every key with no values; real values only in `.env.local` (gitignored). Pull with `vercel env pull` (orchestrator).

## 9. Lanes, phases and gates

| Lane | Agent | Owns | Starts |
|---|---|---|---|
| L1 Frontend foundation + brand + web | Haiku | `frontend/` root config, `packages/**`, `apps/web/**` | G0 (immediately) |
| L2 Rust backend | Haiku | `backend/**` | G0 (immediately) |
| L3 Admin portal | Haiku | `frontend/apps/admin/**` | after L1 `FE-01..FE-05` |
| L4 Review | Opus | `docs/reviews/**` | per task as it reaches `review` |
| L5 Deploy | orchestrator | env, Vercel, DB migrate/seed, `docs/status/L5.md` | G3 |
| L6 Tooling & quality gates | Haiku 5.5 (xhigh) | `mise.toml` (toolchains, tasks, kache), pnpm store + catalog, `scripts/worktree.sh`, formatter/linter config, Husky, commitlint, `scripts/ci.sh`, `.github/workflows/ci.yml`, codebase fix-up | G4 (`DP-04` done) |
| L7 PR workflow | Haiku 5.5 (xhigh); orchestrator for merge settings | PR template, `CONTRIBUTING.md`; merge gate (`scripts/merge.sh`), `pre-push` guard, the GitHub `ci` run; merge settings (orchestrator) | G4 |
| L8 Quality & ops | Haiku 5.5 (xhigh) | E2E smoke, observability, dependency updates | G6 |
| L9 Product increments | Haiku 5.5 (xhigh) | follow-on features (task paths) | G6 + `QA-01` |
| PR review (L6+) | Opus 5.5 (medium), fresh run per head SHA | verdict comment on the PR | per PR |

| Gate | Green when |
|---|---|
| **G0 Contracts** | this plan + `docs/contracts/*` + `tasks.json` committed and frozen |
| **G1 Foundations** | `pnpm install && pnpm typecheck && pnpm lint && pnpm build` pass (web + packages); `cargo fmt/clippy/test` pass with migrations, auth verifier, `/health`, `/v1/me`, onboarding |
| **G2 Features** | all L2 endpoints in `api.md` §14 implemented with tests; admin signs up → onboarding → dashboard against a local API; web homepage complete |
| **G3 Review** | L4 has no open `BLOCKER` in `docs/reviews/`; every L3 screen and L2 feature reviewed |
| **G4 Release** | production deploys of api/admin/web, migrations + seed applied, demo script (§10) passes on production URLs |
| **G5 Quality gates** | `TQ-01..TQ-10` merged: `mise.toml` is the single entry point (local == CI), kache and the pnpm store reuse work in a second worktree, whole repo fmt/lint clean, hooks active, `scripts/ci.sh` green and a GitHub `ci` run success on every merged PR head (`.github/workflows/ci.yml`) |
| **G6 PR workflow** | `PR-01`, `PR-02` done: the merge gate stands in for branch protection (a GitHub `ci` run success on the head, `VERDICT: PASS` naming the full head SHA, commitlint title; `pre-push` refuses direct pushes to `main`; squash only); a PR has gone through review → merge |
| **G7 Increments** | each `QA-*`/`OP-*`/`NX-*` merged with green CI + `PASS`; orchestrator redeploys and reruns §10 plus the new task's smoke step |

Parallelism: L2 and L3 never talk; they meet at `api.md`. L3 may stub `lib/api.ts` responses from `api.md` examples until a local API runs. L1 writes `@superhost/validation` from `api.md` before L3 starts.

## 10. Demo script (release acceptance)

1. Open web, read the homepage, click **Start free** → admin sign-up; create an account → lands on an empty dashboard in a personal org.
2. Sign out; sign in as `demo@superhost.app` / `SuperHost-Demo-2026!` → dashboard shows today's check-in and check-out, cleanings due, open tickets, occupancy.
3. Properties → Dune House: info, vault reveals wifi/door code, photos upload (drag a JPEG > 5 MB) and render.
4. Calendar: create a reservation overlapping an existing one → refused with a clear message; create a valid one; add a block.
5. Listing → copy iCal export URL, open it → valid `.ics`; paste an iCal import URL (e.g. the export URL of another listing) → Sync now → result counts.
6. Reservation checking out today → Check out → turnover appears on Cleaning board with checklist.
7. Sign in as `cleaner@superhost.app` → sees only own tasks, door code visible for assigned property, completes checklist, uploads a photo, marks done.
8. Sign in as `fixit@superhost.app` → sees assigned ticket, comments, sets vendor + cost, resolves.
9. Back as demo → Team: invite `new@example.com` as cleaner (pending); Audit shows every change above.

## 11. Risks

| Risk | Mitigation |
|---|---|
| Better Auth JWT details (alg, claim names, `getToken` shape) differ in 1.7.28 | L3 task AD-02 prints a decoded token and the JWKS once; L2 verifier is alg-locked to EdDSA but key-type tolerant; contract change request if different |
| Better Auth CLI rename (`@better-auth/cli` deprecated → `auth`) | pinned `auth@1.7.28`; fallback: SQL from `auth generate` applied manually |
| Neon pooler + sqlx prepared statements | API uses `DATABASE_URL_UNPOOLED` |
| Vercel container cold starts / no DB on preview | `/health` independent of DB; pool lazy (`connect_lazy`) |
| iCal feeds vary (Vrbo/Booking formats, TZID date-times) | parser takes date part only; fixtures for Airbnb + Vrbo; per-event savepoints; conflicts reported, never fatal |
| SSRF via iCal URL | https only, private IP rejection, size/time limits |
| Public Blob store exposes uploaded docs by URL | random suffix; UI warning; no secrets in uploads; Rust validates host/path |
| Parallel agents in one working tree (git index lock, lockfile churn) | AGENTS.md git rules: add explicit paths, retry on lock, only L1/L3 touch `pnpm-lock.yaml` and never concurrently (L3 starts after L1 foundation) |
| Haiku agents drift from contracts | contracts are exhaustive; L4 reviews against them; tasks cite sections |
| Cross-table reservation/block overlap race | property row lock (`FOR UPDATE`) in `calendar_guard` + per-table exclusion constraints |
| Preview deployments can't sign in (issuer = prod origin) | v1 tests on localhost and production only; documented |

## 12. After L5: tooling, PR workflow and increments (L6–L9)

Rules live in `AGENTS.md` §9; this is the shape.

**Toolchain and worktrees (L6, first).** `TQ-07` makes root `mise.toml` the single entry point: it pins node, pnpm, rust and kache and defines every task (`install`, `setup:hooks`, `check[:backend|:frontend]`, `test[:…]`, `build[:…]`, `ci`, `db:up`, `migrate:local`, `seed:local`, `dev:api|web|admin`, `fmt[:…]`, `lock:backend`, `cache:*`, orchestrator-only `deploy:*`). `scripts/ci.sh` and GitHub Actions (`jdx/mise-action`) call the same `mise run` tasks, so local == CI. `TQ-08` routes rustc through kache (`RUSTC_WRAPPER` in `mise.toml [env]`): one `target/` per worktree, outputs shared through the kache store, CI caches the store. `TQ-09` sets pnpm's `virtualStoreType: project` (the global store breaks Next 16 Turbopack; see the compatibility note below) and moves shared third-party versions into a `catalog:`. `TQ-10` adds `scripts/worktree.sh` / `mise run wt:new|wt:rm|wt:ls`, so a task worktree is one command and starts warm.

Order: `DP-04` → `TQ-01`, `TQ-02`, `TQ-07` in parallel → `TQ-08` (after 07), `TQ-03` (after 01+02) → `TQ-09` (after 03+07) → `TQ-04` (after 03+07+09; shared devDeps go in the catalog, single-use ones pin in their package), `TQ-05` (after 03+07+08), `TQ-10` (after 07+08+09) → `TQ-06` (after 04+05+08+09) → `PR-02` (after 06+10+`PR-01`).

Compatibility: Next 16 uses Turbopack, and vercel/next.js#93556 reports Turbopack failing to resolve `next/package.json` under pnpm's global virtual store. The repo therefore uses `virtualStoreType: project`; CI sets `PNPM_CONFIG_VIRTUAL_STORE_TYPE=project` to match. kache 2.x needs both `kache` and `kache-engine` (the release tarball ships both); `kache init` is never run.

**Quality gates (L6).** One config per tool, the same commands everywhere: pre-commit (fast, staged files) → `scripts/ci.sh` (the `mise run` tasks CI runs) → GitHub Actions (`.github/workflows/ci.yml`), which starts on a pull request's open or ready event and by hand after a push (`gh workflow run ci.yml --ref <branch>`), since runs are billed.

| Stage | JS/TS/JSON/CSS | Rust | Commits |
|---|---|---|---|
| `.husky/pre-commit` | lint-staged: `oxlint --deny-warnings` + `oxfmt --check` on staged files | `cargo fmt --all --check` when staged files match `backend/**/*.rs` | – |
| `.husky/commit-msg` | – | – | `commitlint --edit` |
| `scripts/ci.sh [dir] [js\|rust\|all]` | `mise run install`, `check:frontend` (typecheck, lint, format), `test:frontend`, `build:frontend` | `mise run check:backend` (fmt, clippy `-D warnings`), `test:backend` (needs Postgres; DB tests must run, not skip) | – |
| `.github/workflows/ci.yml` (PR + push to `main`) | job `js` → `scripts/ci.sh . js` | job `rust` → `scripts/ci.sh . rust` with `postgres:17` service | job `commits` (PRs): commitlint over `base..head` and the PR title |

The fix-up pass (`TQ-03`) lands the stricter configs on the whole codebase in mechanical commits (`style:` formatting, `refactor:`/`fix:` lint fixes) with no behavior change.

**PR workflow (L7).** Branch `feat|fix|chore/<scope>-<slug>` → PR titled as a Conventional Commit + task id → a GitHub `ci` run on the head (`gh workflow run ci.yml --ref <branch>` after each push) → fresh Opus 5.5 (medium) review posted on the PR, headed `VERDICT:` with a `Reviewed head: <full 40-character SHA>` line → orchestrator merges with `mise run pr:merge -- <n>`. Max 4 open PRs. Branch protection is unavailable: GitHub refuses it for this private repository on the free plan (HTTP 403). The merge gate replaces the required checks `js`, `rust`, `commits` and the approving review. `scripts/merge.sh` squashes only when the newest CI run for the head concluded `success`, the latest verdict that names the full head SHA is `PASS`, and the title passes commitlint, with `--match-head-commit` pinning the merge to that head. `.husky/pre-push` refuses direct pushes to `main`. Repo allows squash merges only, deletes merged branches, squash title = PR title. GitHub Actions runs `.github/workflows/ci.yml` when a pull request opens or leaves draft, and when someone starts it by hand; pushes start no run. All agents share one GitHub account, so the gate, the CI check and the verdicts are process controls, not security controls (CONTRIBUTING.md, Limits).

**Increments (L8–L9).** `QA-01` E2E smoke first, so every later increment adds a spec. Then in parallel (≤ 4 PRs): `OP-01` observability, `OP-02` dependency updates, `NX-01` invite emails, `NX-02` scheduled iCal sync, `NX-03` guest house manual, `NX-04` owner reports and CSV export, `NX-05` in-app notifications. Each touches contracts only in its own PR (listed in its `paths`) and is deployed by the orchestrator after merge.

## 13. Ebaar Homes pivot (lane L10)

Owner decisions (2026-11-27): rebrand to **Ebaar Homes Limited**; one company, not SaaS; a guest-facing booking site whose main CTA is **Book now**; guest accounts with password or one-time code (SMS via AppStract, email via Plunk, following full-circle); admin fluid layout, full-width tables, calendar redesign, proper selects and range date pickers; the warm earthy palette. Everything below is the planner's resolution of what the owner left open. Contracts: `data-model.md` §9, `api.md` §15–§20, `providers.md`, `design-tokens.md` (rewritten).

### 13.1 Decisions

| # | Decision | Why |
|---|---|---|
| D1 | **Internal names stay**: `@superhost/*` packages, `superhost*` crates, `SUPERHOST_API_URL`, `sh_org` cookie, Neon `superhost-db`, Vercel projects `superhost-hq`, `superhost-hq-admin`, `superhost-hq-api`, iCal `UID …@superhost.app`. **Every user-facing string changes** (titles, metadata, copy, emails, SMS, OG images, iCal `PRODID`, `/health` keeps `service: "superhost-api"`, which no user sees). | A rename touches every import, the lockfile, Cargo, CI, env names and the Vercel project URLs that are the JWT issuers; it buys users nothing. The user-visible names are the custom domains (D12), so project names never show. |
| D2 | **Single storefront org** flagged `is_storefront`; public and guest APIs resolve it server-side. Onboarding never creates orgs; personal orgs are unreachable; staff join by invitation only. | One business; no tenant can be chosen by a client. A DB flag survives reseeding (an env org id would not). |
| D3 | **One auth host on one site** (revised 2026-11-27 when the production domains went live): web `https://ebaarhomes.com`, admin `https://app.ebaarhomes.com`, API `https://api.ebaarhomes.com`. One Better Auth configuration in a new `@superhost/auth` package; handler at `app.ebaarhomes.com/api/auth`; session cookie on `.ebaarhomes.com` (`crossSubDomainCookies`); one issuer. Guest vs staff is decided by `app.members`, not by the token. The web reads sessions server-side with the same config; its browser auth calls go to a same-origin proxy (`ebaarhomes.com/api/auth/*` → `app.ebaarhomes.com/api/auth/*`), so there is no cross-origin call and no CORS. | All three origins are one *site* (same registrable domain), so one `SameSite=Lax` cookie covers web and admin and a person has one login. One issuer, one key set and one `auth migrate` remove dual-issuer machinery. Staff routes already require membership, so a guest token reaching them is refused by data. |
| D4 | **Booking = request**: guest picks dates → public availability + quote → `POST /v1/guest/bookings` creates a `tentative` reservation (`source = 'website'`, on the property's `direct` listing, linked to the guest) holding the dates for 24 h → staff Confirm or Decline in admin → email (Plunk) + SMS (AppStract) to the guest; staff are emailed on each request. Expired holds free the dates lazily (no cron). No online payment; `payment_status` and `payment` objects reserve the shape. | Matches the existing calendar model (exclusion constraint, channel listings); no scheduler needed; staff keep control while payment is offline. |
| D5 | **Public data** is an allow-list (`data-model.md` §9.5): website fields, photos marked public, price of the direct listing, per-night availability booleans. Never vault fields, parking info, notes, address line 2, other channels, other guests. The street address is shown to the guest only after confirmation. | Least exposure; the door code stays a staff secret even for confirmed guests (staff send arrival details themselves). |
| D6 | **Date pickers**: `react-day-picker 10.0.2` wrapped in `@superhost/ui` + Base UI Popover; selects stay on Base UI Select/Combobox. | Base UI 1.9 has no calendar; an accessible range grid is hard to hand-build. Apps never import it directly. |
| D7 | **Providers** are admin-managed, AES-256-GCM encrypted (`APP_ENCRYPTION_KEY`), with a log sender when not configured; codes never logged; `INTERNAL_SERVICE_TOKEN` for Better Auth → Rust. Same as full-circle, minus Paystack/Didit and minus modes/countries. | Owner instruction; one business needs no per-country or test/live split (AppStract test keys are flagged in responses). |
| D8 | **Market (owner, 2026-11-27): Ghana by default, guests from anywhere.** Currency `GHS`, timezone `Africa/Accra`. SMS one-time codes and booking SMS go only to verified `+233` mobile numbers (AppStract). Guests outside Ghana sign up and in with a password or an **email code** (Plunk); the phone field accepts any E.164 number, but SMS is never sent to a non-`+233` number and the phone-code option is shown only for `+233`. Senders: email `bookings@ebaarhomes.com`, SMS sender ID `EbaarHomes`. | AppStract covers Ghana networks only; email works worldwide. |
| D9 | Fonts stay (Anton / Inter / JetBrains Mono); layout language of DESIGN.md stays; colours replaced (`design-tokens.md` §3, contrast table §3.1). | Owner asked for new colours, not a new layout language. |
| D10 | Superseded: `NX-01` (invite emails via Resend → EB-06 via Plunk), `NX-03` (guest house manual → EB-11/EB-13 booking detail). Kept: `NX-02` (iCal autosync, Ebaar still lists on channels), `NX-04` (re-scoped to internal reports), `NX-05` (staff notifications), `QA-01`, `OP-*`. Their migration numbers move after L10's. | Avoids two email stacks and two guest pages. |
| D11 | Production demo data ("Coastline Stays") is removed (owner confirmed 2026-11-27), together with its three demo users; production gets an empty "Ebaar Homes" storefront owned by the owner's real account. The public site shows its empty state until staff publish a real home. Demo data lives only in local/preview databases. | Fake homes on a live booking site would mislead real guests. |
| D12 | Production domains (live): `ebaarhomes.com` (www → apex), `app.ebaarhomes.com`, `api.ebaarhomes.com`; the `superhost-hq*.vercel.app` names remain aliases only. Previews on `*.vercel.app` cannot share the cookie (Public Suffix List), so guest sign-in is tested locally and in production only, as before. | Orchestrator fact, 2026-11-27. |

### 13.2 Scope

**In L10:** rebrand + palette (web, admin, emails, OG); `@superhost/ui` Select/Combobox/Calendar/DatePicker/DateRangePicker; admin fluid layout, full-width tables, form controls; calendar redesign (timeline + month + agenda); `connectors` crate (Plunk, AppStract SMS), encrypted provider settings, admin Integrations screen and activity log; notifications (booking emails/SMS, staff invitation email); internal OTP route; guest auth on the web (password, email code, phone code, password reset by code, email verification); staff invitation-only sign-up; public property API and website settings in admin; guest booking requests, my bookings, guest cancel; staff confirm/decline; homepage rewrite, homes list, property page, booking flow, account, privacy and terms pages (draft copy, owner edits later); migrations 0007–0009; new seed; production rollout.

**Not in L10:** online payment (Paystack shape reserved), instant booking, dynamic pricing/fees/discounts/taxes, reviews, guest messaging threads, delivery webhooks (Plunk, AppStract), SMS outside Ghana, social login, guest ID verification, multi-language, dark mode, a scheduler for hold expiry, door-code delivery to guests.

### 13.3 Authentication topology

```
 Browser (one cookie: __Secure-better-auth.session_token, Domain=.ebaarhomes.com, HttpOnly, Secure, SameSite=Lax, Path=/)
   │
   ├─ https://ebaarhomes.com (apps/web)                     server components / actions only
   │    auth UI pages → authClient (same origin: /api/auth/*)
   │    app/api/auth/[...all]/route.ts = same-origin PROXY ──server-to-server──► https://app.ebaarhomes.com/api/auth/*
   │       (Set-Cookie passed through unchanged; no browser cross-origin call, so no CORS)
   │    server: auth = betterAuth(authOptions())  (same secret + DB, no handler mounted)
   │       auth.api.getSession / getToken  ──► api.ebaarhomes.com /v1/public/*  (no auth)
   │                                         ──► api.ebaarhomes.com /v1/guest/*  Bearer <JWT>
   │
   ├─ https://app.ebaarhomes.com (apps/admin)
   │    app/api/auth/[...all]/route.ts  THE Better Auth handler (issuer = audience = https://app.ebaarhomes.com)
   │       trusts x-ebaar-client-ip only with a valid x-ebaar-proxy-token (AUTH_PROXY_TOKEN), else strips it
   │       email+password, emailOTP, phoneNumber, jwt (public.jwks), nextCookies, rateLimit (database)
   │       send code ──► POST https://api.ebaarhomes.com/internal/otp  (Bearer INTERNAL_SERVICE_TOKEN)
   │    (app) pages ──► /v1/*  Bearer <JWT> + X-Org-Id (storefront org; membership required)
   │
   └─ https://api.ebaarhomes.com (superhost-api): verifies one issuer via JWKS (api.md §0.2)
```

- **`@superhost/auth`** (new package `frontend/packages/auth`, server-only, depends on `better-auth` only): `authOptions(env)` returns the single Better Auth configuration both apps use: `database` (pg Pool, `DATABASE_URL`), `secret` (`BETTER_AUTH_SECRET`, same value on admin and web), `baseURL` = `BETTER_AUTH_URL` (`https://app.ebaarhomes.com`), `trustedOrigins` = `[BETTER_AUTH_URL, ...WEB_ORIGINS]` (`https://ebaarhomes.com`, `https://www.ebaarhomes.com`; `http://localhost:3000` locally), `advanced.crossSubDomainCookies = { enabled: true, domain: AUTH_COOKIE_DOMAIN }` (`ebaarhomes.com`; unset locally, where cookies are host-scoped not port-scoped, so `localhost:3000` and `:3001` already share them), `emailAndPassword { enabled, minPasswordLength 10, maxPasswordLength 128, requireEmailVerification: true, autoSignIn: false }` (sign-up returns no session; the UI goes to `/verify?email=…`, the guest enters the email code, and `emailVerification.autoSignInAfterVerification: true` signs them in), `user.changeEmail.enabled: false` in L10 (the core link flow stays off; the emailOTP plugin's verified change-email flow is the only one the portal offers); a phone-only account keeps the unverified placeholder email (so email invitations stay refused, while a phone invitation is accepted with `phoneNumberVerified`), `advanced.ipAddress.ipAddressHeaders: ["x-ebaar-client-ip", "x-forwarded-for"]`, `advanced.useSecureCookies` = true outside development (cookie name `__Secure-better-auth.session_token`); plugins: emailOTP (length 6, `expiresIn` 300, `allowedAttempts` 3, `sendVerificationOnSignUp` true, `overrideDefaultEmailVerification` true), phoneNumber (length 6, 300 s, 3 attempts, validator `^\+[1-9]\d{7,14}$`, `signUpOnVerification` with the placeholder email of `data-model.md` §9.1), `jwt` (issuer = audience = `BETTER_AUTH_URL`, `expirationTime` 15m, payload `email`, `name`, `emailVerified`, `phoneNumber`, `phoneNumberVerified`), `nextCookies`; `rateLimit` (§13.4, storage database). Also exports `sendOneTimeCode` (ported from full-circle `one-time-code.ts`: https only outside development, `redirect: "error"`, `cache: "no-store"`, development-only console line), `placeholderEmail()`, `isPlaceholderEmail()`. Better Auth stays **1.7.28** (plugins ship in core; no new npm dependency).
- **Admin (`apps/admin/lib/auth.ts`)**: `betterAuth(authOptions(env))` + the `/api/auth/[...all]` handler; owns `auth:migrate` (the only Better Auth schema migration). Keeps the cookie gate and `/onboarding` (accepts invitations, then `/dashboard`); adds `/no-access` for signed-in non-members. The staff `/sign-up` page stays as the invitation landing (`?email=` prefilled); account creation itself is open (every account is a guest until invited).
- **Web (`apps/web/lib/auth.ts`)**: `betterAuth(authOptions(env))` used server-side only for `auth.api.getSession({ headers })` and `auth.api.getToken({ headers })` (the shared cookie reaches `ebaarhomes.com`). **Same-origin auth proxy (primary design, review B2):** `apps/web/app/api/auth/[...all]/route.ts` exports `GET` and `POST` that forward the request server-to-server to `${BETTER_AUTH_URL}/api/auth/<same path and query>` with `redirect: "manual"`, `cache: "no-store"`, forwarding the body and only these headers: `cookie`, `content-type`, `accept`, `user-agent`, `origin` (the browser's, `https://ebaarhomes.com`, which is in `trustedOrigins`), plus `x-ebaar-client-ip` (first entry of the incoming `x-forwarded-for`, else `x-real-ip`) and `x-ebaar-proxy-token: AUTH_PROXY_TOKEN`; it returns the upstream status, body, `content-type`, `location` and **every** `Set-Cookie` (`headers.getSetCookie()`) unchanged. `Domain=.ebaarhomes.com` cookies set through it are valid for the web host. The browser never calls `app.ebaarhomes.com` from the website, so **no CORS is configured anywhere**. `lib/auth-client.ts` = `createAuthClient({ plugins: [emailOTPClient(), phoneNumberClient()] })` with the default same-origin base path. Admin's `app/api/auth/[...all]/route.ts` wraps `toNextJsHandler(auth)` and removes `x-ebaar-client-ip` (incoming request headers are immutable, so it builds a new `Request` with a copied `Headers` object and passes that on) unless `x-ebaar-proxy-token` equals `AUTH_PROXY_TOKEN` (constant-time), so per-IP rate limits see the guest's IP, not the web server's. `proxy.ts` gates `/bookings*`, `/account`, `/homes/*/book` with `getSessionCookie(request, sessionCookieConfig)` (the same prefix and secure flag as `authOptions`, exported by `@superhost/auth`), as a fast path; the real check is `getSession`. `lib/api.ts` (server-only): `/v1/public/*` without a token (`next: { revalidate: 60 }` for property pages), `/v1/guest/*` with the token, `no-store`.
- **Cookies**: `__Secure-better-auth.session_token` (and Better Auth's other cookies), HttpOnly, Secure, `SameSite=Lax`, `Path=/`, `Domain=.ebaarhomes.com` in production; host-only `better-auth.session_token` on `localhost` (shared across ports). One session for web and admin; signing out on either ends it on both. **Rule:** because the cookie reaches every subdomain, no `*.ebaarhomes.com` record may ever point at a third-party host (Plunk tracking domains, status pages, docs sites); the orchestrator checks Vercel DNS in EB-16 and on every DNS change.
- **Schema migrations**: `pnpm --filter @superhost/admin auth:migrate` only (against `DATABASE_URL_UNPOOLED`; additive).
- **"My bookings": `/bookings` server component → `GET /v1/guest/bookings` with the guest JWT; ownership is enforced in Rust by `guest_user_id`; the web never filters client-side.

### 13.4 Rate limits

| Where | Rule |
|---|---|
| Better Auth (the auth host), `rateLimit.storage = "database"`, **per IP** (the guest's IP via the trusted `x-ebaar-client-ip` from the web proxy) | default 100 req / 60 s per IP; `/sign-in/email` 5/60 s; `/sign-up/email` 3/60 s; `/email-otp/send-verification-otp` 3/60 s; `/phone-number/send-otp` 3/60 s; `/email-otp/*` and `/phone-number/verify` 10/60 s; `/forget-password/*` 3/300 s |
| Rust `/internal/otp` | per recipient: 1 per 30 s, 5 per hour; **SMS only** global cap 300 per hour, logged at error level (`api.md` §19.1); no global cap on email codes |
| Rust guest bookings | 3 open requests per guest, 10 creates per guest per 24 h (`data-model.md` §9.4) |
| Rust integration test sends / invitation resends | 5 per hour per provider / 3 per hour per invitation |
| Vercel Firewall | optional rate rule on `/api/auth/*` at the edge (orchestrator, EB-16, only if abuse is seen) |

### 13.5 Booking flow

```
/homes/[slug] (server: GET /v1/public/properties/{slug} + /availability for 6 months)
  DateRangePicker (disabled nights) + guests → server action getQuote → GET /quote → lines + total
  "Request to book" → /homes/[slug]/book?…  (proxy → /sign-in?next=… if signed out)
    sign in / sign up (password + email code, or phone code)  → back to /book
    form (name, phone, notes, house rules ✓) → server action createBooking (Zod) →
      POST /v1/guest/bookings { idempotencyKey }  ──► Rust, one tx:
         lock property (FOR UPDATE) → sweep expired holds → overlap checks → rules (§9.4) →
         insert reservation tentative/website/hold 24h → audit booking.request → commit
         after commit: email guest + SMS guest + email owners/managers (notification_log rows)
      → redirect /bookings/EB-XXXXXX (REQUESTED, "we reply by <hold time>")
admin: dashboard "Pending requests" / Reservations → Requests / calendar bar → Confirm | Decline(reason)
      → POST /v1/reservations/{id}/confirm|decline → guest email + SMS
guest: /bookings/EB-… shows CONFIRMED + address line 1, or DECLINED + reason; may cancel while REQUESTED
```

### 13.6 Environment matrix additions

| Variable | api | admin | web | Notes |
|---|:-:|:-:|:-:|---|
| `APP_ENCRYPTION_KEY` | ✓ | – | – | 32 random bytes, base64 (`openssl rand -base64 32`). The seed binary needs the same value in the operator's shell when it writes provider rows (`providers.md` §0). Losing it makes stored provider secrets unreadable (re-enter them). |
| `INTERNAL_SERVICE_TOKEN` | ✓ | ✓ | – | ≥ 32 chars random, **same value** on api and admin; server-only. The web never calls `/internal/*` (least privilege) |
| `AUTH_PROXY_TOKEN` | – | ✓ | ✓ | ≥ 32 chars random, same value on admin and web; lets the auth host trust `x-ebaar-client-ip` from the web proxy |
| `BETTER_AUTH_ISSUER` / `BETTER_AUTH_AUDIENCE` / `BETTER_AUTH_JWKS_URL` | ✓ (unchanged) | – | – | already `https://app.ebaarhomes.com` (+ `/api/auth/jwks`) in production |
| `BETTER_AUTH_URL` | – | ✓ (unchanged) | **✓ new** | `https://app.ebaarhomes.com` on **both** apps (the auth host; on web also the proxy target) |
| `BETTER_AUTH_SECRET` | – | ✓ | **✓ new** | **same value** on admin and web (one auth configuration) |
| `AUTH_COOKIE_DOMAIN` | – | ✓ | ✓ | `ebaarhomes.com` in production; unset locally and on previews |
| `WEB_ORIGINS` | – | ✓ | ✓ | trusted origins for the auth host: `https://ebaarhomes.com,https://www.ebaarhomes.com` |
| `WEB_URL` / `ADMIN_URL` | ✓ | – | – | `https://ebaarhomes.com` / `https://app.ebaarhomes.com`, links in emails/SMS |
| `APP_ENV` | ✓ | ✓ | ✓ | now also read by web/admin (`sendOneTimeCode` development behaviour) |
| `DATABASE_URL` | – | ✓ | **✓ new** | web reads sessions from the same Neon DB (pooled) |
| `SUPERHOST_API_URL` | – | ✓ (unchanged) | **✓ new** | `https://api.ebaarhomes.com`; server-only on web too; never `NEXT_PUBLIC_*` |
| `NEXT_PUBLIC_WEB_URL` | – | ✓ (now used) | – | `https://ebaarhomes.com`; admin "View on website" links |
| `NEXT_PUBLIC_ADMIN_URL` | – | – | ✓ | `https://app.ebaarhomes.com`; footer "Staff sign-in" only |
| `NEXT_PUBLIC_CONTACT_EMAIL` / `NEXT_PUBLIC_CONTACT_PHONE` | – | – | optional | footer and contact section; hidden when empty |

Provider secrets are **not** env vars (`providers.md` §0). Local defaults: `BETTER_AUTH_URL=http://localhost:3001` on web (proxy target), `WEB_ORIGINS=http://localhost:3000`, no `AUTH_COOKIE_DOMAIN`; `INTERNAL_SERVICE_TOKEN`, one shared `BETTER_AUTH_SECRET` and `AUTH_PROXY_TOKEN` and `APP_ENCRYPTION_KEY` generated by `scripts/worktree.sh` for new worktrees (EB-09 adds them to `wt:new`'s generated env files).

### 13.7 Target tree additions

```
backend/crates/connectors/                 # superhost-connectors: plunk.rs, appstract_sms.rs, lib.rs (+ tests with a local stand-in server)
backend/crates/superhost/src/crypto.rs     # AES-256-GCM seal/open, EncryptionKey::from_base64
backend/crates/superhost/src/features/
  integrations/   {mod,routes,service,repo,dto,error,registry}.rs
  notifications/  {mod,routes,service,repo,dto,error,email,sms,otp,templates}.rs   # + /internal/otp, /v1/notifications/log
  public/         {mod,routes,service,repo,dto,error}.rs                           # /v1/public/properties*, capabilities
  bookings/       {mod,routes,service,repo,dto,error}.rs                           # /v1/guest/*, confirm/decline, hold sweep
  website/        {mod,routes,service,repo,dto,error}.rs                           # /v1/properties/{id}/website
backend/crates/superhost/src/auth/guest.rs # GuestUser extractor (AuthUser + mirrored claims)
backend/crates/superhost/src/internal.rs   # /internal router + constant-time token check
backend/crates/superhost/migrations/0007_ebaar_enums.sql 0008_ebaar_storefront.sql 0009_ebaar_notifications.sql
frontend/packages/auth/                    # @superhost/auth (server-only Better Auth options/plugins)
frontend/packages/ui/src/{calendar,date-picker,date-range-picker,combobox}.tsx
frontend/packages/validation/src/{public,guest,bookings,website,integrations}.ts
frontend/apps/web/
  proxy.ts  lib/{auth.ts,auth-client.ts,api.ts,env.ts,dates.ts,money.ts}
  app/(site)/{page.tsx,homes/page.tsx,homes/[slug]/page.tsx,homes/[slug]/book/page.tsx,privacy/page.tsx,terms/page.tsx}
  app/(account)/{bookings/page.tsx,bookings/[ref]/page.tsx,account/page.tsx}
  app/(auth)/{sign-in,sign-up,verify,forgot-password}/page.tsx
  features/{marketing,homes,booking,account,auth}/{components/,actions.ts,queries.ts,index.ts}
frontend/apps/admin/app/(app)/settings/integrations/page.tsx  app/no-access/page.tsx
frontend/apps/admin/features/{integrations,website}/…
```

### 13.8 Deploy and production impact (EB-16, orchestrator only)

Current production: web `https://ebaarhomes.com` (www → apex), admin `https://app.ebaarhomes.com`, API `https://api.ebaarhomes.com` (Vercel projects `superhost-hq`, `superhost-hq-admin`, `superhost-hq-api`; the `*.vercel.app` names are aliases only). Admin/API env already point `BETTER_AUTH_*` at `https://app.ebaarhomes.com` and `SUPERHOST_API_URL` at `https://api.ebaarhomes.com`. Neon `superhost-db` holds the "Coastline Stays" demo org and three demo users.

1. **Before merging EB-08/EB-09:** set the new env vars (§13.6) on all three projects (API first). Turning on `AUTH_COOKIE_DOMAIN` signs everyone out once (host-only cookies are replaced); tell staff.
2. **Migrate** (in order): `mise run migrate:production` (0007, 0008, 0009; additive; existing rows get defaults; no downtime), then admin `auth:migrate` (adds the phone-number columns and `rateLimit`).
3. **Deploy** API → admin → web (`deploy:*` tasks). The old admin keeps working against the new API (all changes additive); the old web is static marketing.
4. **Backup:** before step 5 (the bootstrap), create the Neon branch `pre-ebaar-<YYYYMMDD>` from production and record its id in `docs/status/L10.md` (kept until G8; the rollback for steps 5–6).
5. **Bootstrap (before anyone signs up):** orchestrator adds Plunk's DNS records for `ebaarhomes.com` on Vercel DNS and waits for DKIM to verify; requests/confirms the AppStract sender ID `EbaarHomes`; reads `encryptionKeyCheck` from `https://api.ebaarhomes.com/health`; then runs `seed --storefront-bootstrap --owner-email <owner email, typed at runtime> --expect-key-check <that hex>` with the production `APP_ENCRYPTION_KEY`, `SEED_PLUNK_API_KEY` and `SEED_APPSTRACT_API_KEY` in its shell only (never on disk) → storefront org + pending owner invitation + both providers `active` (`data-model.md` §9.7). After waiting 5 minutes for the API's provider cache (or redeploying the API), `/v1/public/capabilities` reports `emailCodes: true` (and `smsCodes: true` once the sender ID is approved).
6. **Legacy demo removal:** `seed --remove-legacy-demo`, delete the printed blobs, run `remove-legacy-users` (deletes `demo@`, `cleaner@`, `fixit@superhost.app` with sessions and accounts), then `seed --remove-legacy-users-mirror`, and again 15 minutes later (`data-model.md` §9.7 step 3).
7. **Owner:** signs up on `ebaarhomes.com` with the invited email, verifies by email code, signs in to `app.ebaarhomes.com` → onboarding accepts the owner invitation → checks Integrations (both `LIVE`, "Send test" each) → invites staff from Team (Plunk emails).
8. **Content:** staff create the real properties, a `direct` listing each, upload and mark photos, fill the Website tab, publish.
9. **Smoke:** §13.9 steps on production with the owner's account and a test guest account (cancel the test request afterwards); `/health` shows `encryption: configured`, `internalToken: configured`; signing in on `ebaarhomes.com` also signs in on `app.ebaarhomes.com`.

Rollback: every migration is additive, so reverting a deploy is safe; data deleted in steps 5–6 is restored from the `pre-ebaar-*` Neon branch; disable bookings by unpublishing properties; disable codes by disabling the providers (log mode).

### 13.9 Demo script after the pivot (local / preview, seeded per `data-model.md` §9.6)

1. Web home shows the Ebaar brand, three homes with GHS prices, the search bar; "Book now" → `/homes`.
2. Osu Garden Flat: gallery placeholder, facts, availability (booked nights struck through), pick 3 nights → quote GHS 2 850.00.
3. Request to book → sign up with a new email + password → 6-digit code (printed by the log sender in development) → back to the form → send → `/bookings/EB-…` shows REQUESTED with the hold time.
4. Open admin (`localhost:3001`): same session, "No staff access". Sign out; sign in with phone `+233200000001` by SMS code → `guest@` sees the confirmed `EB-7K3Q9P` with the address, the live request and the expired one.
5. Admin as `owner@ebaar.example` → dashboard "Pending requests" lists the new request → calendar timeline shows the terracotta REQUEST bar → Confirm → guest page shows CONFIRMED; notification log shows `booking_confirmed` (logged).
6. Admin calendar: drag a range over booked nights → refused inline; valid range → block; month view and 360px agenda view render.
7. Property → Website tab: unpublish East Legon Studio → it disappears from the web; republish.
8. Integrations: both providers in LOG MODE; enter a fake Plunk key → test fails with a clear error; disable.
9. Team: invite `new@ebaar.example` as cleaner → `emailStatus: logged`; admin `/sign-up` without an invitation is refused.
10. Old v1 checks (vault reveal, iCal export, check-out → turnover, cleaner/fixit views) still pass.

### 13.10 Risks

| Risk | Mitigation |
|---|---|
| Auth proxy drops a `Set-Cookie` or rewrites headers | proxy passes every `Set-Cookie` via `getSetCookie()` and `redirect: manual`; a unit test with a fake upstream asserts two cookies and a 302 pass through unchanged |
| Web and admin build different auth options | both call `authOptions()` from `@superhost/auth`; a unit test asserts plugin ids and cookie settings |
| Previews cannot share the production cookie | previews keep host-only cookies; guest flows are tested locally and on production (as v1) |
| OTP SMS cost abuse | Better Auth + Rust per-recipient limits, global hourly cap, Ghana-only numbers, Vercel Firewall rule if needed |
| Codes silently not delivered in production | log sender returns `503 PROVIDER_NOT_CONFIGURED` outside development; capabilities hide the channel; sign-up disabled until Plunk is live |
| A guest token on staff routes | org routes require `X-Org-Id` + membership; negative tests in EB-08 (guest token → 400/403) |
| Hold sweep missed → stale dates blocked | expiry applied on every read and inside `calendar_guard` before overlap checks; test with an expired seeded hold |
| `APP_ENCRYPTION_KEY` lost/rotated | `key_version` column; documented re-entry; no secret in env to fall back to |
| Public API leaks private fields | allow-list DTOs; a serialisation test lists forbidden keys (EB-10, EB-11) |
| Palette contrast regressions | contrast table (design-tokens §3.1) is the rule; reviewers check text on terracotta/taupe/mortar |
| `react-day-picker` major API drift | pinned 10.0.2 in `packages/ui/package.json`; wrapped once in `@superhost/ui`; apps never import it |
| Production demo data removal | owner approval in the EB-16 PR; blobs listed before delete; staging rehearsal on a Neon branch first |

### 13.11 Lane L10 order

```
PR-02 ── EB-01 rebrand+tokens ─┬─ EB-02 ui pickers ── EB-04 admin layout
                               └─ EB-03 migrations ── EB-05 providers ── EB-06 notifications+OTP ── EB-08 rust guest routes + tenancy
EB-07 integrations UI (EB-04, EB-06)
EB-09 shared auth host + proxy (EB-01, EB-02, EB-04, EB-08)
EB-10 public API + website tab (EB-03, EB-04, EB-06, EB-08)
EB-11 booking engine, Rust (EB-04, EB-06, EB-08, EB-10) ─┬─ EB-18 admin requests UI (EB-04) ── EB-12 calendar (EB-02, EB-04)
                                                         └─ EB-17 web auth pages (EB-02, EB-09) ── EB-13 web booking site (EB-10) ── EB-14 homepage (EB-01, EB-02, EB-10)
EB-15 seed + legacy scripts (EB-09, EB-11)        EB-16 production rollout (EB-07, 12, 13, 14, 15, 18)
```

No two L10 tasks without an ordering share a file, except the append-only `frontend/packages/validation/src/index.ts` barrel and `docs/status/L10.md` (re-review S4; checked by pairwise scan of `paths`). Lockfile rule: a branch that changes `frontend/pnpm-lock.yaml` rebases on `origin/main` and reruns `pnpm install`; the lockfile is never hand-merged.

`EB-01` and `EB-03` start in parallel; then up to four PRs open at once (AGENTS.md §9). The authoritative graph is `docs/tasks.json` (`depends_on`). Every L10 task follows AGENTS.md §9 (branch, PR, GitHub `ci` run, fresh Opus review, orchestrator merge); an E2E spec is added when `QA-01` has merged, otherwise the PR body lists the manual check. Gate **G8 Pivot** = EB-01..EB-18 merged and deployed, §13.9 passing locally/preview and §13.8 step 9 on production. EB-09/EB-17 and EB-11/EB-18 were split after review (S9) so each PR stays one reviewable unit.

## 14. Guest engagement release (lane L11)

Owner request (2026-12-01): a guest list with stats, suspension and bans; reviews requested during and after a stay, with "Guest choice" style badges; a real-time website chat with a bot, staff replies, a support role and one-hour escalation; About, Guest experiences and services, and Corporate and extended stays pages; a staff analytics page. Process: this plan first (GE-00), then build web first, then backend and admin, then deploy. Haiku 5.5 (xhigh) codes one card per branch and PR; a fresh Opus 5.5 (medium) run reviews each head (AGENTS.md §9). Contracts: `data-model.md` §10, `api.md` §21–§30, `providers.md` §8–§10, `design-tokens.md` §8 (all amended by GE-00; the orchestrator approves them on the GE-00 PR). §14 wins over §1–§13 where they differ.

### 14.1 Decisions

| # | Decision | Why |
|---|---|---|
| G1 | **Support role** `support` (migration 0018, alone). Can: dashboard stay panels, calendar and reservations read, confirm/decline website requests, check in/out, request and moderate reviews, contact messages, chat, bot answers and canned replies, create tickets (sees tickets they reported); receives booking-request and chat-waiting messages. Cannot: guests, analytics, team, audit, integrations, org settings, any reservation/block/property/listing/website/upload edit, cleaning tasks, vault secrets. Owner, admin, manager invite it; owner and admin change it. Matrix: `data-model.md` §10.8. | The orchestrator's default, with two refinements from the code: cleaning tasks stay closed (the default listed no cleaning access and `can_view_property_secrets` would otherwise need a support branch), and tickets follow the cleaner rule ("reported by me") because "create tickets" without seeing them is useless and seeing all tickets was not asked. PR #61 (admin role) is the template. |
| G2 | **Guest identity is computed, not stored.** Key `u_<user id>` for registered non-staff users; `e_<md5 email>` / `p_<md5 phone>` for contacts known only from manual stays. Manual stays join a registered guest only through a **verified** matching email or phone. | No sync job and no new write path on every reservation write; contacts typed by staff never merge into an account unless the account proved that contact. Scale (one storefront) allows a CTE per request; the contract caps the design at ≈ 50 000 reservations. |
| G3 | **Likelihood to book again** = a rule table with points and reasons (`data-model.md` §10.3), score 0–100, Low/Medium/High, labelled "Estimate"; an active restriction forces 0. | Transparent and testable; staff can see why. No model, no data leaves the system. |
| G4 | **Restrictions** store only proved or identifying contacts (a registered guest's user id plus **verified** email and phone; a contact guest's own email or phone) and match the caller's user id, email, phone and the booking's `contactPhone` against them (caller side verified or not), so a new account does not evade them and a ban never spills onto someone whose address another person typed. A guest's page shows, and can lift, every row that matches their account or verified contacts, including rows created while they were only a contact. Suspended: no new booking requests until a date. Banned: no new requests **and no payment of existing confirmed bookings** (a ban means staff will review those bookings; letting money move first only creates refunds). Chat and review links stay open for both (they are how a guest reaches staff). Existing bookings are never cancelled automatically; staff see a pill and a banner. The guest sees one neutral sentence. Staff cannot be restricted. | Owner asked for ban/suspend; the orchestrator asked for explicit payment and chat effects. |
| G5 | **Reviews**: one per reservation; tokens hashed with PostgreSQL `sha256()` (no new crate); 30-day single-use links; staff request during (`checked_in`) or after (`checked_out`); automatic request 2 h after `checked_out_at`, or after the scheduled checkout for checked-in stays; never for confirmed-but-never-checked-in stays (no-shows), cancelled stays, iCal (channel) stays, or stays due before the launch marker or more than 7 days ago. Published on submit; O/A/M/S hide with a reason. | The 7-day window stops a long cron outage from flooding guests; the launch marker (`release_markers`) implements "never blast past stays". Channel guests review on the channel. |
| G6 | **Badges**: Bayesian score with prior weight 3 over the kind's mean, minimum 3 reviews and average ≥ 4.0, ranked separately for apartments and spaces: "Guest choice", "2nd guest favourite", "3rd guest favourite". Computed on read. | A count-weighted score stops one 5-star review from beating twenty 4.8s. Cheap to compute for a handful of homes; no denormalised column to keep in sync. |
| G7 | **Chat transport**: HTTP (server actions → API) for every write and for polling; the WebSocket is **push-only** (new messages and inbox changes). Changed from the default "messages over the socket". | One write path with the existing validation, idempotency, rate limits and audit; the socket carries no authority, so a socket bug cannot write data; the polling fallback is the same code path, not a second protocol. Latency stays sub-second when the socket is up. |
| G8 | **WebSocket**: axum `ws` feature; one-time 60 s ticket from a server action, sent as the first frame (never in the URL); `Origin` allow-list before upgrade; 4 KiB frames; 20 frames / 10 s; server ping 25 s; server-initiated reconnect at 270 s (< Vercel's 300 s); resume by sequence; one `PgListener` per instance on `DATABASE_URL_UNPOOLED`, ids-only `pg_notify` payloads, content re-read from the database per socket; socket opened only while the widget panel or the admin inbox is open. The socket URL comes from the ticket response (`CHAT_SOCKET_URL` on the API); no `NEXT_PUBLIC_*` API URL. | Vercel facts in the brief: WebSockets work with Fluid compute, close at max duration, instances differ per connection and scale down; container-runtime support is unconfirmed, so the design degrades to polling and the orchestrator verifies the upgrade in production (GE-24). |
| G9 | **Chat identity**: httpOnly `eb_chat` cookie (30 days) created only when the panel opens, hash stored; the cookie identifies a **browser**, the guest JWT a **person**. A conversation linked to a guest is shown only with that guest's login, is never re-linked to another guest, and signing out clears the cookie. Visitor routes are callable **only by the web server** (`WEB_SERVICE_TOKEN`), not public; the web also sends a salted hash of the client IP (`X-Chat-Client`, never the IP) for a per-client new-conversation limit. | Narrower than a public API: an attacker must go through the website's server actions, which also bound request size. Lets the API trust nothing from the browser. A shared browser must not show one guest's booking conversation to the next person. The cookie alone is attacker-minted, so the per-client limit stops one script from exhausting the global cap. |
| G10 | **Escalation**: a conversation waiting 60 minutes without a staff reply is escalated once per waiting episode; **at most one digest per org per hour** (email + Ghana SMS) to every owner, admin, manager and support member with a verified contact, counting all conversations waiting ≥ 60 minutes; the SMS part in at most **12 digests per org per 24 h** (then email only, with an error log); a conversation that waits through the hourly gate goes into the next digest and is marked notified only then; no names or message text. Added: one **visitor follow-up** (email and/or a Ghana-mobile SMS `chat_reply_visitor_sms`) when a staff reply is unread for 30 minutes and the visitor has not written since, once per reply episode and at most once per 6 hours. | The owner's rule; the caps bound SMS cost whatever an anonymous visitor does (24 emails and 12 SMS per staff member per day at worst); the follow-up exists because an anonymous visitor who leaves would otherwise never see the answer. |
| G11 | **Scheduler**: a Vercel **Schedules** path schedule `*/5 * * * *` (`requestMethod: "GET"`) on the API project → `GET /internal/cron/tick` with `CRON_SECRET` (constant time). The team plan is **Pro**. Vercel's docs call `crons` legacy and point to `schedules`; a path target works for a container project. Jobs run sequentially within a 10 s budget inside the existing 15 s request timeout (no special timeout), each under a `job_leases` lease, each claiming rows by conditional update or unique insert. `mise run cron:tick` locally. Fallbacks (legacy `crons`, then admin project forwarding) documented in `providers.md` §9. | Five minutes is precise enough for one- and two-hour rules and costs 288 wake-ups a day; every-minute would keep the container warm for little gain. Keeping the shared timeout avoids a second layer config. |
| G12 | **Analytics**: first party; web beacon → same-origin `/api/visit` → API with `WEB_SERVICE_TOKEN` (one token for chat visitor routes and ingest, instead of a dedicated analytics token). Daily salt in the DB, deleted after 2 days; hash of salt + IP + user agent; IP and user agent never stored or logged; GPC and DNT honoured (no row at all); bots and floods dropped; normalised path allow-list (booking refs and review tokens never stored); 13-month retention. Reports read operational tables for payments, bookings, occupancy, revenue, reviews and chat. | The privacy page promise ("no analytics trackers") stays true in spirit and is rewritten precisely (GE-22). One web-to-API token is simpler to rotate than two and both uses are server-to-server from the same app. |
| G13 | **Payments analytics completeness; refunds recorded, not issued**: a job marks `initialized` attempts older than 60 minutes `abandoned`; the connector maps Paystack `abandoned` to a new `Abandoned` status. **Refunds are issued in the Paystack dashboard**; the admin has no refund button and the API no refund-creating route. Refunds are recorded in `payment_refunds` from the refund webhook **by asking Paystack** (`GET /refund/{id}`, or the paged list filtered to the attempt's transaction) and by a reconcile job, matched to the paid attempt by Paystack's own transaction reference or id; shown read-only on the reservation and counted in analytics. `payment_status = refunded` only when fully refunded. | The owner asked for refunds to be reported in analytics, not issued from the admin, and keeping money movement in Paystack removes a double-refund risk. Today nothing writes `abandoned` and refunds are unrecorded (verified in `payments/service.rs` and `connectors/src/paystack.rs`); the webhook envelope also requires `data.id` and `data.reference` for every event; Paystack's refund list has no documented reference filter, so matching is done on Paystack's answer. |
| G14 | **New pages** `/about`, `/experiences`, `/corporate` with final draft copy in `design-tokens.md` §8.2–§8.4: no dates, counts, testimonials, prices, partners or response promises beyond facts already on the site (24-hour reply to requests, Paystack after confirmation). Services are "on request, subject to availability"; each card opens the contact form prefilled. Header: pill from `xl` with `More` menu; grouped menu below `xl`. | "Invent no facts"; the pill cannot hold eight links at 1024px. |
| G15 | **All schema in one early card** (GE-02: `0018` enum alone, `0019` everything else, verbatim from the contract, schema tests) instead of one migration per feature card. | Migration numbers are global and `ebaar_schema.rs` asserts them; per-card migrations would force a merge order on otherwise independent cards. EB-03 set this precedent. |
| G16 | **New tables use `text` + `CHECK` for states**, not PostgreSQL enums (except the role, which must be the existing enum). | No future enum-only migrations. |
| G17 | **Charts** hand-written SVG in `@superhost/ui` (`BarChart`, `MeterBar`, `StatTile`) with a table equivalent for every chart. | "No new chart library"; accessibility. |

**Changed from the orchestrator's defaults** (each also listed in the GE-00 PR body): G1 cleaning closed and tickets "reported by me" for support (and no refunds for anyone: refunds are issued in the Paystack dashboard, G13); G4 bans block payment of existing bookings while suspensions do not, chat and review links stay open; G7 push-only socket with HTTP writes; G9 visitor routes require `WEB_SERVICE_TOKEN` (not public); G10 the hourly digest gate, the daily SMS cap and the visitor follow-up email; G11 a `schedules` path entry with `GET` and the shared 15 s timeout with a 10 s job budget; G12 one `WEB_SERVICE_TOKEN` instead of a dedicated analytics token; G15 one schema card.

### 14.2 Scope

**In L11:** everything in §14.1; seed data for every feature; privacy page rewrite; route/contract tests (negative first).

**Not in L11:** LLM answers, typing indicators, file attachments in chat, chat for staff-to-staff, push notifications, review replies by staff, review editing by guests, photo reviews, automatic cancellation of a restricted guest's bookings, **issuing refunds from the admin or the API** (refunds are made in the Paystack dashboard; L11 records and reports them), third-party analytics, cookie banners (no non-essential cookies), multi-currency totals, exports (CSV) of analytics, A/B tests, translated pages, prices on the services page, online booking of services.

### 14.3 Flows

```
CHAT
 browser widget ──server action──► web (features/chat/actions.ts) ──X-Web-Service-Token + X-Chat-Visitor (+ guest JWT)──► api /v1/chat/visitor/*
   │                                                                                         │ one tx: message seq, waiting flags, pg_notify(ids)
   │◄──ticket + socketUrl────────── web ◄────────── POST /v1/chat/visitor/ticket ───────────┘
   └──wss://api…/v1/chat/socket  first frame {auth,ticket} ──► api instance: PgListener(chat_events) → broadcast → socket task re-reads rows → push
 admin inbox: same with JWT + X-Org-Id; staff ticket from POST /v1/chat/ticket
 no socket → server-action polling (5 s open panel, 15 s inbox summary)

SCHEDULER   Vercel Schedules */5 ──GET /internal/cron/tick (Bearer CRON_SECRET)──► jobs: chat.escalate, reviews.auto_requests,
            chat.visitor_followup, payments.abandon, payments.refund_reconcile, daily purges (each leased, bounded, idempotent)

REVIEWS     staff "Request a review" or job (checkout + 2 h) → review_requests (hash) → email/SMS link ${WEB_URL}/reviews/<token>
            web page /reviews/<token> (Referrer-Policy: no-referrer) → POST /v1/public/reviews/lookup|submit {token,…} →
            review published → badges computed on public reads

ANALYTICS   page view → navigator.sendBeacon('/api/visit') → web route (drop GPC/DNT/bots, add ip/ua/country) →
            POST /v1/web/analytics/page-views (WEB_SERVICE_TOKEN) → hash with today's salt in SQL → analytics_events (no ip/ua)
            admin /analytics → GET /v1/analytics/{traffic,properties,payments,operations}

REFUNDS     made in the Paystack dashboard (never from the admin) → Paystack refund.* webhook → GET /refund/{id}
            (or the paged list filtered to the attempt) → match by Paystack's transaction ref/id → payment_refunds
            reconcile job re-checks pending → payment_status refunded when full → read-only card + analytics
```

### 14.4 Threats and abuse

| Threat | Control |
|---|---|
| Browser-to-API socket widens the attack surface | Push-only socket, no writes; ticket from a server action (JWT or web token behind it), 60 s single use, hash stored, never in URLs or logs; `Origin` allow-list before upgrade; frame size/rate limits; per-identity and per-instance socket caps; content re-read with authorization per push; staff membership re-checked at auth and at least every 270 s by reconnect. No CORS is added (WebSocket upgrades are not CORS-governed; the `Origin` check replaces it). |
| Chat spam / cost (SMS) | Visitors never receive SMS; staff digests at most one per org per hour, SMS in at most 12 digests per org per 24 h; visitor message limits per browser; new conversations 10 per hour per client hash (`X-Chat-Client`, salted IP hash from the web server) and 120 per hour globally; contact form 5/hour; body 2 000 chars; follow-up email at most once per 6 h per conversation. |
| Cross-visitor leakage | One open conversation per browser and person; a guest-linked conversation only with that guest's JWT (also for socket tickets), never re-linked, cookie cleared on sign-out; visitor DTOs omit contacts and other conversations; NOTIFY carries ids only; serialisation tests list forbidden keys. |
| Stored XSS through chat or reviews | All text rendered as React text (never `dangerouslySetInnerHTML`); emails HTML-escape every variable; review display names refuse `@` and `://`. |
| Review link guessing / reuse | 244 random bits (two uuid v4), hash only, 30-day expiry, single use under a conditional update, one review per reservation (unique); the token is in the website path only (no-referrer, analytics reduces it to `/reviews`) and reaches the API only in POST bodies. |
| Fake reviews | Only a token sent to the stay's own contact can create one; staff can hide with an audited reason. |
| Restriction evasion | Matching the caller's email and phone (and `contactPhone`) against stored verified or identifying contacts; staff see the pill on manual bookings. |
| Restriction spill-over | Unverified contacts of a registered guest are never stored on a restriction, so typing someone else's address before a ban does not block its owner. |
| Restriction misuse | O/A/M only, reason required, audited, liftable, staff unrestrictable, guest never sees the reason. |
| Analytics privacy | No cookies; IP/UA never stored or logged; salt deleted after 2 days; GPC/DNT honoured; path allow-list strips refs and tokens; 13-month retention; no third party. |
| Analytics poisoning | Ingest only via the web server token; bot list; 120 events per visitor hash per hour; `/other` capped per day; reports are labelled estimates. |
| Cron endpoint abuse | Separate `CRON_SECRET`, constant time, `GET` only, body ignored, bounded work, leases; a forged call can at most run idempotent jobs early. |
| Forged or mismatched refund records | No refund is created here; webhook signature checked; every refund fetched from Paystack and stored only when Paystack ties it to a paid attempt of the storefront (reference or transaction id); audit `refund.record`/`refund.update`. |
| Escalation leaks | Digests contain counts and a link only. |
| Support role over-reach | Service-level checks per `data-model.md` §10.8 with negative tests on every route group (GE-04). |

### 14.5 Environment matrix additions

| Variable | api | admin | web | Notes |
|---|:-:|:-:|:-:|---|
| `CRON_SECRET` | ✓ | – | – | ≥ 32 random chars; Vercel sends it as `Authorization: Bearer` on schedule (and legacy cron) calls. Local default in `mise.toml` `dev:api` (GE-05) |
| `WEB_SERVICE_TOKEN` | ✓ | – | ✓ | ≥ 32 random chars, **same value** on api and web, server-only (never `NEXT_PUBLIC_*`); chat visitor routes and analytics ingest, and the HMAC key of the `X-Chat-Client` hash. Generated by `scripts/worktree.sh` for new worktrees and defaulted in `mise.toml` (GE-05) |
| `CHAT_SOCKET_URL` | ✓ | – | – | `wss://api.ebaarhomes.com/v1/chat/socket`; unset → tickets answer `503 SOCKET_UNAVAILABLE` and clients poll. Local `ws://localhost:8080/v1/chat/socket` (GE-09) |
| `CHAT_ALLOWED_ORIGINS` | ✓ | – | – | `https://ebaarhomes.com,https://www.ebaarhomes.com,https://app.ebaarhomes.com`; local `http://localhost:3000,http://localhost:3001` (GE-09) |

Unchanged and reused: `WEB_URL`, `ADMIN_URL` (links), `DATABASE_URL_UNPOOLED` (already preferred by the API pool; also the `PgListener`), `APP_ENV`. `API_CORS_ORIGINS` stays unset in production.

### 14.6 Target tree additions

```
backend/crates/superhost/migrations/0018_member_support_role.sql 0019_guest_engagement.sql
backend/crates/superhost/src/jobs/{mod,lease,registry,tick}.rs          # GE-05 (+ one registry line per job card)
backend/crates/superhost/src/auth/web_service.rs                        # GE-05
backend/crates/superhost/src/features/
  guests/    {mod,routes,service,repo,dto,error,likelihood,restrictions,jobs}.rs   # GE-06
  reviews/   {mod,routes,service,repo,dto,error,tokens,badges,jobs}.rs             # GE-07, GE-10
  chat/      {mod,routes,service,repo,dto,error,texts,tickets,jobs}.rs             # GE-08, GE-13
  chat/socket/{mod,hub,listener,protocol}.rs                                       # GE-09
  analytics/ {mod,routes,service,repo,dto,error,ingest,jobs}.rs                    # GE-12
  payments/  {refunds,jobs}.rs                                                     # GE-11
backend/crates/superhost/tests/{engagement_schema,support_role,cron,guests,reviews,review_jobs,chat,chat_socket,chat_jobs,refunds,analytics}.rs
frontend/packages/ui/src/{stat-tile,bar-chart,meter-bar,rating-input}.tsx         # GE-03
frontend/packages/validation/src/{guests,reviews,chat,analytics,payments}.ts
frontend/apps/web/app/(site)/{about,experiences,corporate}/page.tsx               # GE-01
frontend/apps/web/app/(site)/reviews/[token]/page.tsx  features/reviews/**        # GE-15
frontend/apps/web/features/chat/**                                                 # GE-16
frontend/apps/web/app/api/visit/route.ts  features/analytics/**                    # GE-22
frontend/apps/admin/app/(app)/{guests,chat,reviews,analytics}/**  features/{guests,chat,reviews,analytics}/**
```

### 14.7 Stack amendment (§3.2)

- `axum = { version = "=0.8.9", features = ["ws"] }` from GE-09. It pulls `tokio-tungstenite` and its dependencies transitively at the versions axum 0.8.9 requires (recorded in `Cargo.lock`); **no direct dependency is added, not even a dev-dependency**: `tests/chat_socket.rs` speaks WebSocket itself over `tokio::net::TcpStream` (a hand-written HTTP/1.1 upgrade request with a fixed `Sec-WebSocket-Key`, masked client text frames, unmasked server frames and close frames parsed by hand, a small helper inside the test file).
- `sqlx::postgres::PgListener` is part of the existing `postgres` feature. Hashes use PostgreSQL's `sha256()`; random tokens use `uuid` v4 (getrandom). The web's `X-Chat-Client` HMAC uses Node's built-in `crypto`. No other crate or npm package is added in L11.

### 14.8 Deploy and production (GE-24, orchestrator only)

1. **Before deploying:** generate `CRON_SECRET` and `WEB_SERVICE_TOKEN` (`openssl rand -base64 48`); set on `superhost-hq-api`: `CRON_SECRET`, `WEB_SERVICE_TOKEN`, `CHAT_ALLOWED_ORIGINS`, `CHAT_SOCKET_URL`; on `superhost-hq` (web): `WEB_SERVICE_TOKEN` (same value). Admin needs no new variable.
2. **Backup:** Neon branch `pre-engagement-<YYYYMMDD>` from production; record its id in `docs/status/L11.md`.
3. **Migrate:** `mise run migrate:production` (0018, then 0019; additive; 0019 inserts the default bot answers for the storefront and the `guest_engagement` release marker — the moment automatic review requests start counting from).
4. **Deploy** API → admin → web (`deploy:*`). Old admin and web keep working against the new API (all changes additive).
5. **Verify the API:** `/health` shows `cron`, `webServiceToken`, `chatSocket` configured; the project's Schedules view lists `engagement-tick` (`/internal/cron/tick`); within 10 minutes `app.job_leases` has rows with `last_status = 'ok'`; a WebSocket upgrade from `https://ebaarhomes.com` origin succeeds (`ready` frame) and one from another origin is refused. If the upgrade fails on the container runtime: unset `CHAT_SOCKET_URL` (clients poll) and record it; if the schedule does not run, apply the `providers.md` §9 fallbacks in order (legacy `crons`, then the admin project).
6. **Paystack:** confirm the webhook URL is unchanged (refund events arrive on the same URL); with a test-mode payment, make a GHS 1 refund **in the Paystack dashboard** (the only place refunds are issued) and watch the reservation's read-only Payments card show it, then `REFUNDED` once Paystack processes it.
7. **Smoke** (§14.9 steps on production, with a test guest and the owner's account); then invite the first support member if the owner wants one.

Rollback: revert deploys in reverse order (schema is additive; old code ignores the new tables); unset `CHAT_SOCKET_URL` to disable sockets; remove the `schedules` entry (or `CRON_SECRET`) to stop jobs; restore data from the Neon branch only if a job misbehaved.

### 14.9 Verification and demo script (local, seeded by GE-23)

1. Web header at 1440px shows Apartments, Spaces, Experiences, Corporate, About, More (How it works, FAQ, Contact); at 1024px and 360px the grouped menu; `/about`, `/experiences`, `/corporate` render the §8 copy; "Ask about this" on Airport pickup opens `/contact` with the subject and message prefilled.
2. `/homes` sorted Recommended: Osu Garden Flat shows `GUEST CHOICE` and `★ 4.8 · 4 reviews` (seeded); its page lists reviews and category bars.
3. Open the chat on the home page: greeting + quick questions; pick "How do I pay?" → instant bot answer; type a question → acknowledgement; connection line shows `LIVE`. In admin as `support@ebaar.example` the Chat badge shows 1; reply → the visitor sees it within a second without reloading. Stop the API's socket (`CHAT_SOCKET_URL` unset) → the widget shows `UPDATES EVERY FEW SECONDS` and still receives replies. Sign in as `guest@ebaar.example`, send a message, sign out → the widget opens empty (new browser identity) and the guest's conversation is not shown.
4. Seeded waiting conversation older than an hour → `mise run cron:tick` → `notification_log` shows `chat_waiting_staff` to owner, admin, manager, support (logged); write a new visitor message in another conversation and move its `awaiting_since` back 2 hours (documented SQL in the seed notes) → a second tick within the hour sends nothing (hourly gate) and that conversation stays unclaimed (`escalated_for` null).
5. Support member: reservations visible, Confirm a request works, Edit/Cancel buttons absent and the API refuses them (`403`); Guests, Analytics, Team absent.
6. Check out a seeded stay, move `checked_out_at` back 3 hours (documented SQL in the seed notes), `mise run cron:tick` → `review_request` logged once; open the link printed by the log sender → submit 5 stars → it appears on the property page; the link now says "already have your review"; staff hide it with a reason → it disappears from the web.
7. Admin Guests as the owner: `guest@ebaar.example` shows bookings, stays, spend, likelihood `HIGH` with reasons; suspend until next week → as the guest, a new booking request shows the neutral sentence; sign up a new account with the same phone → also refused; lift → allowed.
8. Ban a guest with a confirmed unpaid booking → their Pay button gets the neutral message; the reservation in admin shows `BANNED` and the banner.
9. Analytics after browsing a few pages: Traffic shows visitors and top pages; with Global Privacy Control enabled in the browser nothing is recorded; Homes shows views and conversion; Payments shows the seeded successful, failed, abandoned and refunded rows; Bookings shows the funnel.
10. Reservation detail as owner and as support: the read-only Payments card shows the seeded attempts, the `REFUNDED` and `REFUND PENDING` recorded refunds and the Paystack-dashboard note; there is no Refund button.
11. Privacy page describes analytics, the chat cookie, the chat per-client hash (salted, IP never stored, cleared after 2 days), chat retention, reviews and restriction records exactly as built.
12. Old flows (§13.9) still pass.

### 14.10 Risks

| Risk | Mitigation |
|---|---|
| WebSockets do not work on the container runtime | push-only design; polling fallback through the same server actions; `CHAT_SOCKET_URL` unset disables sockets without a deploy of the web |
| Vercel Schedules not run for a container project | verified in GE-24; fallbacks: the legacy `crons` entry, then a schedule on the admin project forwarding to the API (`providers.md` §9) |
| A job overruns the 15 s request timeout | 10 s budget, per-call timeouts, small batches, leases; a skipped job runs on the next tick |
| Listener connection holds a Neon compute awake | started only while sockets exist, stopped 120 s after the last one; instances scale down after ~5 idle minutes anyway |
| Socket and HTTP deliver a message twice | clients de-duplicate by `seq`; `clientId` makes sends idempotent |
| Guest CTE slow at scale | indexes on reservations exist; contract caps the design at ≈ 50 000 reservations; revisit with a stored guest table if exceeded |
| Badge flapping between two homes | count-weighted score and minimum count; ties broken deterministically |
| Paystack refund payload or list differs from assumptions | never trusted: fetch the refund by id from Paystack, or page the list and keep only items whose transaction matches the attempt; amounts parsed leniently; reconcile job as a second path; a stand-in test feeds another transaction's refund and asserts it is not stored |
| Escalation SMS cost driven by anonymous visitors | one digest per org per hour, SMS in at most 12 digests per org per day, per-client conversation limit |
| Copy claims something untrue | final copy is in the contract; reviewers check every sentence against §8; owner questions listed in the GE-00 PR |
| Privacy page drifts from behaviour | GE-22 writes it last, after all features merge, from `data-model.md` §10; reviewers compare |
| Support role misses a route | GE-04 adds a route-by-route negative test table for `support` |
| Parallel cards collide on shared lists | append-only rule (§14.11) and `depends_on` for every other shared file |

### 14.11 Lane L11 order (waves; at most 4 PRs open)

```
Wave 0  GE-00 plan, contracts, tasks (this PR)
Wave 1  GE-01 web pages + menu          GE-02 db migrations 0018–0019       GE-03 ui charts, rating input, pills
Wave 2  GE-04 support role (backend)    GE-05 scheduler + caller tokens
Wave 3  GE-06 guests + restrictions     GE-07 reviews core
Wave 4  GE-08 chat over HTTP            GE-10 auto review requests + badges  GE-11 abandoned + recorded refunds   GE-12 analytics backend
Wave 5  GE-09 chat WebSocket            GE-14 admin support role UI          GE-15 web reviews
Wave 6  GE-13 chat escalation jobs      GE-16 web chat widget                GE-17 admin guests   GE-18 admin reviews   GE-20 admin analytics
Wave 7  GE-19 admin chat inbox          GE-21 admin reservation panels       GE-22 web beacon + privacy           GE-23 seed + demo data
Wave 8  GE-24 production rollout (orchestrator)
```

"Web first": GE-01 is the first PR opened (it needs no backend). Then backend (waves 2–4), then the web and admin cards that consume it (waves 5–7). **GE-08 depends on GE-06** (its staff DTO carries `guestRestriction` and the guest key from `features/guests`' public service functions), so chat moved one wave later: GE-08 wave 4, GE-09 wave 5, GE-13 and GE-16 wave 6, GE-19 wave 7. A card may start as soon as its `depends_on` are merged, even if its wave has not started, as long as no more than 4 PRs are open.

**Shared files.** Append-only lists (rebase on `origin/main`, keep every entry, insert at the documented position, never reorder): `backend/crates/superhost/src/features/mod.rs`, `src/router.rs`, `src/jobs/registry.rs` (job order of `api.md` §26), `src/features/notifications/templates.rs` (template names), `frontend/packages/validation/src/index.ts`, `frontend/packages/ui/src/index.ts`, `frontend/apps/admin/features/shell/nav.ts` (sidebar order of `design-tokens.md` §8.8), `docs/status/L11.md`. Every other file touched by two cards is ordered by `depends_on`: `config.rs`/`state.rs`/`mise.toml` GE-05 → GE-09; `features/chat/mod.rs` GE-08 → GE-09 → GE-13; `reservations/**` and `dashboard/**` GE-04 → GE-06 → GE-11; `payments/**` GE-06 → GE-11; `notifications/{email,sms,service,repo}.rs` GE-04 → GE-07 → GE-13 (GE-07 adds `send_review_request`; GE-13 adds `send_chat_waiting_digest`, `send_chat_reply_visitor` and `repo::staff_recipients_with_phone`); `validation/src/reviews.ts` GE-15 → GE-18 → GE-21; `validation/src/chat.ts` GE-16 → GE-19; `validation/src/common.ts` GE-14 only; admin `features/reservations/**` and `features/dashboard/**` GE-14 → GE-21; web `lib/api.ts`, `lib/env.ts`, `app/(site)/layout.tsx` GE-16 → GE-22; web `.env.example` GE-05 → GE-16; web `features/marketing/components/{nav-menu,account-menu}.tsx` GE-01 → GE-16 (sign-out clears the chat cookie); `features/reservations/repo.rs` and `dto.rs` GE-04 → GE-06 → GE-11; `seed/**` and `apps/admin/scripts/**` GE-23 only; `backend/vercel.json` GE-05 only; `connectors/src/paystack.rs` GE-11 only. Lockfiles: GE-09 changes `backend/Cargo.lock` (feature only); no L11 card changes `frontend/pnpm-lock.yaml`.

**Migrations:** only GE-02 adds migrations. A later schema need is a request in `docs/status/requests-L11.md` and a new numbered file owned by a follow-up card.

Gate **G9 Engagement** = GE-01..GE-23 merged, §14.9 passing locally, GE-24 steps 5–7 passing on production.

## 15. Bookable experiences (owner request, 2026-12-01)

The owner asked for the corporate page and the repeated services grid to go (done in #75), and for the services to become bookable extras: choose any while booking with a note, manage the catalogue and prices from the admin, and quote the dynamic ones after accepting the request so the guest can pay. Contracts: `data-model.md` §11, `api.md` §31, `design-tokens.md` §6 (booking flow), §8.3 (experiences page) and §8.8 (admin Experiences). This section wins over §1–§14 where they differ.

### 15.1 Decisions

| # | Decision | Why |
|---|---|---|
| E1 | One `app.experiences` table per org, with `pricingMode` `fixed` or `dynamic`. Fixed has a positive price; dynamic has none until quoted. | The owner explicitly needs both. |
| E2 | Booking add-ons are snapshots in `app.reservation_experiences` (title, mode, price, currency, note, status) and the stay keeps `experiencesMinor` separately from `totalMinor`. | A later edit or deactivation must not rewrite a live booking, and money must be auditable. |
| E3 | Only the storefront's active experiences whose currency equals the stay's are selectable; at most eight; no duplicates; one optional note per item (≤500). | Keeps the total in one currency and prevents vanity requests. |
| E4 | Fixed prices join the total at request time. A dynamic item is `pending` and blocks payment with `422 experiences_pending`; staff quote or decline it on the confirmed reservation, which updates the total in one transaction. | The guest never pays a stale or invented amount. |
| E5 | Quoting is owner/admin/manager only, allowed only while the stay is confirmed and no payment attempt exists (`409 payment_started`). Support keeps reservation reads and the stay flow but no catalogue or prices. | Commercial data; a started charge must not change. |
| E6 | No delete: `active=false` hides an experience. No experience photos are uploaded in this increment; `imageUrl` is an optional site path or https URL, and the six brand images seed the first six. | Keeps the increment out of the uploads feature; real photos can replace the paths. |
| E7 | The ten catalogue rows seed as dynamic with the storefront's active-listing currency (falling back to the org default) (no invented prices); the owner sets fixed prices in the admin. | The site must not publish a price the owner has not chosen. |
| E8 | The public experiences page reads the API; the static catalogue stays only as the contact prefill's slugs. | One source of truth for the page and the booking form. |

### 15.2 Migration

`0020_experiences.sql`: the `experiences_minor` column on `app.reservations`, `app.experiences`, `app.reservation_experiences` and the ten-row storefront seed, exactly as `data-model.md` §11.2. It is additive and safe on the populated database; no existing row is rewritten.

### 15.3 Cards and gates

| Card | Wave | Work | Depends on |
|---|---|---|---|
| EX-01 | 1 | Contracts (§11, §31, design) and migration 0020 with schema tests | – |
| EX-02 | 2 | API catalogue (staff CRUD) and the public list | EX-01 |
| EX-03 | 2 | API booking add-ons, quotes and the payment gate | EX-02 |
| EX-04 | 3 | Web: API-driven experiences page, booking picker, booking detail and payment state | EX-02, EX-03 |
| EX-05 | 3 | Admin: Experiences screen and the reservation quote card | EX-02, EX-03 |
| EX-06 | 4 | Production rollout: migration, deploy order, smoke (orchestrator only) | EX-04, EX-05 |

Up to four PRs at once (AGENTS.md §9). `EX-01` is the only card that may edit the three contracts and `docs/tasks.json`; the orchestrator approves them on its PR. The later cards build to the contracts and add no migration. Gate **G9 Experiences** = EX-01..EX-05 merged and deployed, a real booking with a fixed and a dynamic item quotes and pays, and the admin catalogue survives a deactivate/reactivate round trip.

## 16. Notifications, integrations and phone input (lane L13)

Owner request (2026-12-02, verbatim): "Let's build a full notification system using One signal, for phone numbers use https://gitlab.com/catamphetamine/libphonenumber-js package to make phone number inputting feel natural and smooth. Since OneSignal support RCS and SMS, for numbers that are not ghanaian, send RCS if it fails before sending SMS. The features I'll like is Email, SMS/RCS, Push and In-App. For emails, I should be able to toggle between Plunk and OneSignal, same for SMS, I can also choose to use OneSignal for ghanaian numbers too or not. Also add support for Abstract SMS webhook so I can tell much more info about a sent sms. Redesign the integrations page in the admin portal and build a rich notifications system for Ebaar Homes."

The request asked for this section as §15; §15 already holds Bookable experiences, so this is §16. Contracts: `providers.md` §11–§14, `data-model.md` §12, `api.md` §32, `design-tokens.md` §9, AGENTS.md (L13 notes). §16 wins over §1–§15 where they differ. Process as L11/L12: NT-00 (this plan) first, then one card per branch and PR, Haiku 5.5 (xhigh) codes, a fresh Opus 5.5 (medium) run reviews each head (AGENTS.md §9).

### 16.1 Verified facts (checked 2026-12-02; the plan relies on nothing else about the vendors)

| # | Fact | Source |
|---|---|---|
| F1 | "Abstract SMS" is **AppStract SMS**, the provider the product already uses (same company, `docs.appstractone.com`, send endpoint `POST https://api.appstractone.com/v1/messages`). There is no separate "Abstract" SMS product in this codebase. | owner request + AppStract docs |
| F2 | OneSignal sends SMS and RCS through `POST https://api.onesignal.com/notifications?c=sms` with `include_phone_numbers` (E.164, up to 20 000), auth header `Authorization: Key <App API key>` (keys start `os_v2_app_`). `target_channel` has no `rcs` value: **OneSignal decides RCS or SMS per recipient and sender** and falls back to SMS automatically when RCS fails. The product can only **observe** which one was used (View message `platform_delivery_stats.sms.rcs_delivered` / `sms_delivered`), never choose it per message. | documentation.onesignal.com: rcs-messaging, sms reference, create-message FAQ "Does target_channel sms cover RCS?" |
| F3 | RCS needs a premium RCS sender resource **plus** an SMS sender resource, approved separately; approval typically **8–16 weeks**; in the US carriers prioritise notable brands and 100K+ SMS/month. A test RCS sender is available once an application starts. RCS availability varies by country. | rcs-messaging, sms-registration-requirements |
| F4 | **OneSignal's SMS country list does not include Ghana** (nor any African country). The 40 listed countries: Americas (US, CA, PR, AR, BR, CL, MX, PE), Europe (AT, BE, DK, FI, FR, DE, IS, IE, IT, LU, NL, NO, PL, PT, ES, SE, CH, GB), Asia (HK, IN, JP, MO, MY, PH, SG, KR, TW, TH, TR, AE), Oceania (AU, NZ). | sms-messaging "Supported countries" |
| F5 | The page `docs/event-webhooks` no longer exists ("Page Not Found"); OneSignal's web-SDK setup page now links "Event Webhooks" to **Event Streams**. Event Streams carry `message.sms.delivered`, `message.sms.undelivered`, `message.sms.failed` (SMS "sent" is deprecated for new streams), email `received/opened/clicked/bounced/failed/suppressed/unsubscribed/reported_as_spam`, push `sent/received/clicked/failed/unsubscribed`. **RCS click and reply events are not in Event Streams**; RCS reads/clicks appear only in reports and the View message API. Event kinds do not say RCS or SMS. | event-streams, event-streams-data, rcs-messaging |
| F6 | Event Streams are **not signed**: the stream sends the HTTP method, URL, headers and Liquid JSON body you configure; authentication is a header you choose (e.g. `Authorization: Bearer …`). Each event has a unique `event.id` for de-duplication; recoverable failures are retried with increasing delays; sustained failures can disable the stream. Plan limits: Free 1 stream / 1 000 events per month, Growth 3 / 10 000. | event-streams |
| F7 | OneSignal API limits: create message 150 req/s/app (free), view endpoints **1 req/s/app**. An empty `id` in a `200` response means "not sent" (for example every recipient unsubscribed, i.e. replied STOP). `idempotency_key` (UUID) de-duplicates for 30 days. OneSignal recommends a **dedicated sender for OTP** so a STOP on marketing never blocks codes. | rate-limits, sms reference, sms-verify |
| F8 | OneSignal email: `POST /notifications?c=email` with `email_to`, `email_subject`, `email_body`, `email_from_name`, `email_from_address`, `email_reply_to_address`, `include_unsubscribed` (for account messages), `disable_email_click_tracking`. Needs a verified sending domain (SPF, DKIM, DMARC) and a trust review. | email reference, email-setup |
| F9 | OneSignal web push follows the same-origin policy: **one OneSignal app per origin**, so `ebaarhomes.com` and `app.ebaarhomes.com` need two apps. The service worker `OneSignalSDKWorker.js` must be at the site root and contain `importScripts("https://cdn.onesignal.com/sdks/web/v16/OneSignalSDK.sw.js");`. The page SDK is `https://cdn.onesignal.com/sdks/web/v16/OneSignalSDK.page.js` (v16, CDN, `window.OneSignalDeferred`). `requiresUserPrivacyConsent` / `setConsentGiven` stop all data collection until consent. iPhone/iPad web push works only from a Home Screen web app. | web-sdk-setup, onesignal-service-worker, web-sdk-reference |
| F10 | The official React wrapper is npm `react-onesignal` 3.5.6 (published 2026-06-25); it only injects the same CDN script. **Not used** (no npm dependency for OneSignal). | `npm view react-onesignal` |
| F11 | AppStract webhooks: register with `POST /v1/webhooks` (`url` https, `events`), the signing secret `whsec_…` is shown once. Events `message.sent`, `message.delivered`, `message.failed` (final `undelivered`, `failed` or `expired`), `batch.completed`, `balance.low`, `sender_id.updated`. Envelope `{ id: "evt_…", type, createdAt, data }`; message `data` = `id, to, from, status, segments, reference, batchId, errorCode, refunded`. Headers `X-Signature: t=<unix>,v1=<hex>`, `X-Webhook-Event`, `X-Webhook-Delivery`. Signature = hex HMAC-SHA256 over `<t>.<raw body>` with the signing secret; reject when `|now − t| > 300 s`. Reply 2xx within 10 s; retries after 10 s doubling to hourly for 24 h; **duplicates and out-of-order delivery happen** (de-duplicate by event `id`). `GET /v1/messages/{id}` returns `status, encoding, segments, cost {amount, currency}, errorCode, createdAt, sentAt, deliveredAt, test`. Statuses `queued → sent → delivered | undelivered | failed | expired` (`expired` = no report within 24 h). A message that fails before reaching the network is refunded (`refunded: true`). | docs.appstractone.com: webhooks, webhook-events, message-statuses, errors, API reference |
| F12 | `hmac 0.13` and `sha2 0.11` are already workspace dependencies (`backend/Cargo.toml`, used by the Paystack webhook), so the AppStract signature needs no new crate. | `backend/Cargo.toml` |
| F13 | `libphonenumber-js`: latest **1.13.17 published 2026-11-19** (13 days old today, under the two-week rule); **1.13.16 published 2026-11-10** (22 days). Pin **1.13.16**. MIT, no runtime dependencies. | `npm view libphonenumber-js time` |

### 16.2 Decisions

| # | Decision | Why |
|---|---|---|
| N1 | OneSignal joins as provider **`onesignal`** (`app.provider` value, migration 0021) in the existing encrypted `provider_settings`; one row holds the website app (email, SMS/RCS, guest web push) and, optionally, the admin app (staff web push). Secrets: `apiKey`, `adminApiKey`, `eventStreamToken`; non-secret config: `appId`, `adminAppId`, `emailFromAddress`, `emailFromName`, `emailReplyTo`, `smsFrom`, `smsFromOtp` (`providers.md` §11). | Keeps the admin-managed, AES-256-GCM rule (`providers.md` §0): no OneSignal key in any env var or client bundle. Two apps are forced by F9. |
| N2 | **Routing switches** live in a new one-row-per-org table `notification_settings` (owner writes, O/A/M read): email provider `plunk`/`onesignal`; Ghana SMS provider `appstract_sms`/`onesignal`; fallback on failure; international SMS on/off with a daily cap and a country-prefix allow-list; whether one-time codes may use OneSignal; international SMS codes on/off; push on/off. | The owner asked for toggles; a dedicated table keeps them out of provider secrets and audits them as one record. |
| N3 | **Ghana numbers** (`+233` mobile, the D8 rule) default to AppStract. The owner may switch them to OneSignal, but OneSignal does not list Ghana (F4): the admin shows the warning "OneSignal does not list Ghana for SMS. Messages may fail." and, with fallback on, a **definite** OneSignal refusal retries once through AppStract. | Honours the request without silently breaking Ghana delivery. |
| N4 | **Non-Ghana numbers** get SMS/RCS only through OneSignal, only when "International SMS" is on, the number's calling-code prefix is in the allow-list (default the 38 prefixes of F4's 40 countries), and today's international count is under the cap (default 100). **RCS first, then SMS** is OneSignal's own per-sender behaviour (F2, F3): the product sends one SMS-channel request; when the owner's OneSignal sender has an approved RCS resource for that country OneSignal tries RCS and falls back to SMS; when it has none (or RCS is unavailable in the country) OneSignal sends plain SMS. The product records which one arrived (`deliveredVia = rcs | sms`) from the View message API (§16.4). It never sends a second message itself. | F2: the choice cannot be controlled through the API; a product-side RCS→SMS retry would double-send. |
| N5 | **One-time codes:** email codes follow the email switch; Ghana SMS codes follow the Ghana switch; **but codes go to OneSignal only when the owner turns on "Send sign-in codes through OneSignal"** (default off; with it off, codes use Plunk/AppStract even when the bulk switch says OneSignal, or are refused `503` if those are not live). Non-Ghana SMS codes need a second switch "Sign-in codes to other countries" (default **off**), which requires the first switch, International SMS, and uses `smsFromOtp` when set (F7). | Codes are the most sensitive text the product sends and the main SMS-pumping target; owner decision §16.10 Q3. |
| N6 | **Cross-provider fallback** happens only after a **definite refusal** (local validation, HTTP 400/401/402/403/409/429, provider not live) and at most once per message. Never after a timeout, a 5xx or a network error after the request was written (the first provider may have sent it), never after an asynchronous `undelivered`/`failed` report, and **never after an opt-out** (OneSignal `200` with empty `id`; F7). | Prevents double sends and never routes around a STOP. |
| N7 | **Delivery tracking:** `notification_log` stays one row per message to one recipient on one channel; new `notification_attempts` (one row per provider try, at most 2: the first provider and one fallback) and `notification_status_events` (history) record provider, status, `deliveredVia`, segments, cost, error code, refund flag and timestamps. Inputs: AppStract webhook (§16.4), OneSignal Event Stream, and a reconcile job that polls both providers for non-final attempts. | The owner wants "much more info about a sent SMS"; the webhook alone misses events (retries end after 24 h, F11) and OneSignal's free plan caps stream events (F6). |
| N8 | **AppStract webhook** `POST /v1/public/webhooks/appstract-sms` (matches the Paystack path), HMAC-SHA256 per F11 with the signing secret stored encrypted as AppStract secret `webhookSecret`. Supersedes the L10 deferral (`providers.md` §4.3). The owner sees: sent time (handed to the network), delivered time, final status (delivered, undelivered, failed, no report), the network error code, segments, encoding, cost in GHS, whether a failed message was refunded, low-balance alerts and sender-ID approval changes. | F11, F12. |
| N9 | **OneSignal Event Stream** to `POST /v1/public/webhooks/onesignal` with `Authorization: Bearer <eventStreamToken>`; the owner pastes a token the admin page generates in the browser (it is never returned by the API afterwards) and the exact JSON body of `providers.md` §11.6 (no recipient data). Selected events only: SMS delivered/undelivered/failed, email received/bounced/failed/suppressed, push failed/unsubscribed (≈ 1 event per message, within the free plan for low volume). | F5, F6; no signing exists, so a high-entropy bearer token is the only authentication. |
| N10 | **Push:** OneSignal Web SDK v16 from the CDN (F9), loaded only for a signed-in user who presses "Turn on" (consent required first, `requiresUserPrivacyConsent: true`) or who already has an active subscription on that surface. No `OneSignal.login`/`external_id`, no tags, no OneSignal prompts or bell: the browser gives the API (through a server action) only the OneSignal **subscription id**, stored in `push_subscriptions`; sends target `include_subscription_ids`. Push text is short (title + one line + link) and never contains addresses, codes or amounts. | Least data at OneSignal; no identity-verification JWT is needed because OneSignal never learns who the user is. |
| N11 | **In-app** is the product's own feed in Postgres (`app.notifications`), shown by a bell on the website (guest feed) and in the admin (staff feed), refreshed by server-action polling (60 s while visible, and on open). Not OneSignal In-App Messages. | OneSignal IAM are SDK-driven campaign overlays; a feed we own works without a third party, keeps history and respects AGENTS §2.8 (the chat socket stays the only browser-to-API connection). |
| N12 | **Preferences** per user, audience (`guest`/`staff`), topic (`bookings`, `payments`, `reviews`, `chat`, `account`) and channel (`email`, `sms`, `push`). Locked on: sign-in codes and the four guest booking emails (requested, confirmed, declined, cancelled). In-app is always on. | Guests and staff control noise; contractual records always arrive. |
| N13 | **Phone input:** one `PhoneInput` in `@superhost/ui` and helpers in `@superhost/validation/phone`, built on `libphonenumber-js@1.13.16` **min metadata** (`libphonenumber-js/min`) (§16.6). It replaces the hand-made country list (`apps/web/features/auth/phone.ts`) and the Ghana-only normaliser (`apps/admin/features/auth/phone.ts`). Rust keeps its own E.164 + Ghana checks; routing uses calling-code prefixes, so the backend needs no phone library. | The owner named the package; min metadata keeps the bundle small; country names come from `Intl.DisplayNames` (no extra package). |
| N14 | **Privacy:** email addresses and E.164 numbers sent through OneSignal are stored by OneSignal as subscriptions (F2 `include_phone_numbers` / `email_to` create them). The privacy page (NT-15) names OneSignal, what it receives (address or number, message text, push subscription), why, and where to opt out. Email click tracking is always disabled; SMS uses no `track_link` (a review link carries a token, AGENTS §7). | Owner decision §16.10 Q6; review tokens must never pass through a click tracker. |
| N15 | **No new environment variables.** OneSignal ids and keys are admin-managed; the web reads the public website App ID from `GET /v1/public/capabilities`, the admin reads the admin App ID from `GET /v1/notifications/push-config`. | §0 rule; nothing to set on Vercel. |
| N16 | **Migrations** `0021_notification_enums.sql` (enum values only; an added enum value cannot be used in the transaction that adds it) and `0022_notifications.sql` (tables), both owned by **NT-02**, verbatim from `data-model.md` §12.2. | Global numbering; one card owns schema. |
| N17 | **Roles:** routing settings and providers: O writes, O/A/M read, S/C/X `403` (as integrations, `api.md` §21.1). Delivery log list/detail and stats: O, A, M. Feeds, preferences and push subscriptions: every user for their own (guest routes) and every member for their own staff feed. | Same matrix as today's integrations; the feed is personal data. |

### 16.3 Channels and routing

**Who gets what (events, `providers.md` §14.1 has the texts).** Channels run in parallel, not as a chain: each event writes in-app (when the recipient is a user) and sends each enabled channel the recipient can receive.

| Event (topic) | Audience | Email | SMS | Push | In-app |
|---|---|---|---|---|---|
| `booking.requested` (bookings) | guest | locked on | verified phone, opt-out | opt-out | ✓ |
| `booking.confirmed` (bookings) | guest | locked on | verified phone, opt-out | opt-out | ✓ |
| `booking.declined` (bookings) | guest | locked on | verified phone, opt-out | opt-out | ✓ |
| `booking.cancelled` (bookings) | guest | locked on | – | opt-out | ✓ |
| `booking.quote_ready` (payments) | guest | – | – | opt-out | ✓ |
| `payment.received` (payments) | guest | – | – | opt-out | ✓ |
| `review.requested` (reviews) | guest | opt-out | verified phone, opt-out | opt-out | ✓ |
| `chat.reply` (chat) | guest (linked user) | as today (`chat_reply_visitor`, unchanged) | `chat_reply_visitor_sms` (Ghana contact, once per episode) | opt-out | ✓ |
| `staff.booking_requested` (bookings) | O, A, M, S | opt-out | – | opt-out | ✓ |
| `staff.booking_cancelled` (bookings) | O, A, M, S | opt-out | – | opt-out | ✓ |
| `staff.payment_received` (payments) | O, A, M | – | – | opt-out | ✓ |
| `staff.review_submitted` (reviews) | O, A, M, S | – | – | opt-out | ✓ |
| `staff.chat_waiting` (chat) | O, A, M, S | opt-out | verified phone, opt-out, caps of `providers.md` §8.3 | opt-out | ✓ |
| `staff.sms_balance_low`, `staff.sender_id_updated` (account) | O | – | – | opt-out | ✓ |
| one-time codes, staff invitations | the address/number | locked (not preference-controlled) | as routed | – | – |

**Email route** (any country; placeholder `@phone.ebaar.invalid` addresses are never mailed):

| Setting | First try | On definite refusal (fallback on) | Provider off |
|---|---|---|---|
| email provider `plunk` | Plunk | OneSignal email, if live | the other one if live and fallback on, else log sender (`providers.md` §3) |
| email provider `onesignal` | OneSignal email | Plunk, if live | same |
| one-time code, codes-through-OneSignal **off** | Plunk | – | `503 PROVIDER_NOT_CONFIGURED` outside development |

**SMS route** (verified phone numbers only; `contactPhone` is never texted):

| Number | Setting | First try | On definite refusal (fallback on) | Blocked when |
|---|---|---|---|---|
| Ghana mobile `+233[25]XXXXXXXX` | Ghana provider `appstract_sms` (default) | AppStract | – (OneSignal does not list Ghana, F4; no automatic move to OneSignal) | AppStract not live → log sender |
| Ghana mobile | Ghana provider `onesignal` | OneSignal (`smsFrom`) | AppStract | both not live |
| Ghana one-time code | codes-through-OneSignal off | AppStract | – | AppStract not live → `503` |
| any other E.164 | international SMS on | OneSignal; OneSignal itself tries RCS then SMS (N4) | none (no other provider reaches these numbers) | switch off; prefix not allowed; daily cap reached; OneSignal not live → status `skipped`, error code `sms.international_off` / `sms.country_not_allowed` / `sms.daily_cap` / `sms.provider_off` |
| other E.164 one-time code | both code switches on | OneSignal (`smsFromOtp`, else `smsFrom`) | none | any switch off → `400 sms_country_unsupported`; caps (`api.md` §32.9) → `429` |

**Push and in-app:** push only through OneSignal, only when "Push" is on, OneSignal is live and the user has an active subscription on the surface (`web` = website app, `admin` = admin app); otherwise nothing is sent and no log row is written. In-app rows are always written for user recipients.

### 16.4 Delivery status pipeline

```
send (dispatch)                     provider                         status inputs
───────────────                     ────────                         ─────────────
log row (queued/sent)  ──attempt 1──► AppStract /v1/messages   ──►  webhook /v1/public/webhooks/appstract-sms (HMAC, evt id)
  attempt rows         ──attempt 2──► OneSignal /notifications ──►  Event Stream /v1/public/webhooks/onesignal (Bearer, event.id)
  status events        (fallback only on definite refusal)      ──►  job notifications.reconcile: GET /v1/messages/{id},
                                                                       GET /notifications/{id}?app_id= (rcs_delivered vs sms_delivered)
```

- Status order: `queued` < `sent` < final (`delivered`, `undelivered`, `failed`, `expired`, `bounced`, `suppressed`). A status never moves backwards; the first final status wins, except that a late `delivered` replaces `expired` (AppStract's "no report in 24 h"). Every input is stored in `notification_status_events` with `applied = true|false`.
- The log row mirrors its latest attempt (provider, status, `deliveredVia`, `final_at`).
- Reconcile schedule per attempt: 10 min, 30 min, 2 h, 6 h, 25 h after creation; after the 25 h check a non-final attempt becomes `expired`. OneSignal SMS attempts get one extra check 2 min after `delivered` to learn `deliveredVia`. At most 10 checks per tick, of which at most 4 are OneSignal (1 req/s view limit, F7).

### 16.5 Threats and abuse

| Threat | Control |
|---|---|
| SMS cost and SMS pumping (fraudsters trigger codes to premium numbers) | International SMS off by default; international codes off by default and need two switches; country-prefix allow-list (never `+233` in it); international daily cap (default 100, owner 0..2000); international code caps 20 per hour globally and 5 per hour per prefix; existing per-recipient (1/30 s, 5/h) and Better Auth per-IP limits; the existing 300/h Ghana SMS code cap stays; every cap hit logs one `error` line with counts only. |
| Phone or email enumeration through codes | `/internal/otp` answers the same `200 { status }` shape whether or not an account exists (unchanged); route preview and test sends are owner-only staff routes; refusal codes name the rule, never the account. |
| Webhook forgery | AppStract: HMAC-SHA256 over `t.raw`, constant-time compare, 300 s window, raw body ≤ 16 KiB read before parsing. OneSignal: bearer token ≥ 32 chars compared in constant time (no signing exists, F6). Both: unknown message id → `ignored`; event ids claimed once in `provider_events`; payloads stored only through an allow-list (no phone number, no text); a forged "delivered" can at most mislabel a log row, never send or charge. |
| Webhook replay or out-of-order events | claim by event id; monotonic status rule (§16.4); history keeps every event. |
| PII to a third party | Only the address or E.164 number and the rendered text reach OneSignal; no names as attributes, no `external_id`, no tags; push text without addresses or codes; click tracking off; privacy page names OneSignal; the owner decides (§16.10 Q6). |
| Push hijack (registering another person's subscription id) | Subscription ids are OneSignal UUIDs not shown anywhere; a stolen id only makes the attacker's own notifications reach the victim's browser; sign-out revokes the browser's subscription; `message.push.unsubscribed` events revoke dead ids. |
| Secrets in logs | Webhook handlers never log bodies, headers or numbers; errors carry provider error codes only; secrets as today (`providers.md` §0). |
| DNS takeover via the shared cookie | OneSignal email needs SPF/DKIM/DMARC (F8); only TXT, MX and `_domainkey` records are allowed; any record that makes a `*.ebaarhomes.com` host serve OneSignal web content (link-tracking or landing domains) is refused (AGENTS §7). |
| Opt-out bypass | An empty-id OneSignal answer (recipient said STOP) is final `suppressed` and never falls back to AppStract (N6). |
| Support role over-reach | NT-04/NT-09/NT-08 add negative tests for `support`, cleaners and maintenance on every new staff route. |

### 16.6 Phone input (all forms)

`@superhost/validation/src/phone.ts` (pure, used on server and client) and `@superhost/ui/src/phone-input.tsx` (client). Functions used from `libphonenumber-js/min`, and only these: `AsYouType` (live national formatting as the user types), `parsePhoneNumberFromString` (non-throwing parse, paste of any format, `00` prefix normalised to `+` first), `validatePhoneNumberLength` (`TOO_SHORT`, `TOO_LONG`, `INVALID_COUNTRY`, `NOT_A_NUMBER` messages), `getCountries`, `getCountryCallingCode`, `isSupportedCountry`, and the `PhoneNumber` members `.number` (E.164), `.country`, `.isValid()`, `.formatNational()`, `.formatInternational()`. Not `getType()` (needs max metadata): a Ghana mobile is still `^\+233[25]\d{8}$` (`providers.md` §4.1). Spec: `design-tokens.md` §9.4. Adopted in: web sign-in phone tab, sign-up, account phone (UX-04), booking contact phone, contact form; admin sign-in phone, team invite, settings contact details, reservation guest phone.

### 16.7 Environment matrix

No new variable on any project (N15). Unchanged and reused: `APP_ENCRYPTION_KEY` (OneSignal secrets), `WEB_URL`/`ADMIN_URL` (push links), `CRON_SECRET` (reconcile and purge jobs). Owner actions instead of env: OneSignal account, two apps (origins `https://ebaarhomes.com`, `https://app.ebaarhomes.com`), App API keys, email sender domain, SMS sender (and optional OTP sender, optional RCS sender), Event Stream; AppStract webhook endpoint and its `whsec_` secret. Local development: OneSignal apps may allow `http://localhost:3000` / `:3001` ("Treat HTTP localhost as HTTPS"); without keys everything runs through the log sender.

### 16.8 Target tree additions

```
backend/crates/superhost/migrations/0021_notification_enums.sql 0022_notifications.sql      # NT-02
backend/crates/connectors/src/onesignal.rs   (+ appstract_sms.rs webhook signature, get message)  # NT-03
backend/crates/superhost/src/features/notifications/
  settings.rs routing.rs                                     # NT-04
  dispatch.rs attempts_repo.rs onesignal.rs                  # NT-07
  webhooks.rs status_repo.rs jobs.rs log_view.rs             # NT-09
  inbox.rs preferences.rs push_subscriptions.rs             # NT-08
  events.rs fanout.rs                                        # NT-12
backend/crates/superhost/tests/{notifications_schema,notification_settings,notifications_dispatch,notification_webhooks,notification_inbox,notification_events}.rs
frontend/packages/validation/src/{phone,notifications}.ts   frontend/packages/ui/src/phone-input.tsx
frontend/apps/web/public/OneSignalSDKWorker.js   frontend/apps/web/features/notifications/**   frontend/apps/web/app/(account)/account/notifications/**
frontend/apps/admin/public/OneSignalSDKWorker.js frontend/apps/admin/features/notifications/** frontend/apps/admin/app/(app)/notifications/**
frontend/apps/admin/features/integrations/** (redesign)   frontend/apps/admin/app/(app)/settings/integrations/**
```

### 16.9 Stack amendment (§3.3)

- **`libphonenumber-js` 1.13.16** (published 2026-11-10; MIT; no dependencies) in `packages/validation` and `packages/ui` only, through the pnpm `catalog:`; apps import `@superhost/ui` / `@superhost/validation`, never the package. Approved by the owner's request for this package only.
- **OneSignal Web SDK v16** is loaded at runtime from `https://cdn.onesignal.com/sdks/web/v16/OneSignalSDK.page.js` (page) and imported by `public/OneSignalSDKWorker.js` (service worker); **no npm package** (`react-onesignal` rejected, F10). The CDN path is versioned by major only, which OneSignal does not let us pin; the risk is in §16.11.
- No new crate: `hmac`/`sha2` exist (F12); OneSignal and AppStract calls use the existing `reqwest`.

### 16.10 Owner decisions (asked on the NT-00 PR; defaults apply until answered)

| # | Question | Default in the contracts |
|---|---|---|
| Q1 | Create the OneSignal account and two apps (website, admin); verify the email sending domain; apply for SMS sender resources in the countries you want; apply for RCS (8–16 weeks, F3). Who does it and when? | Everything stays off (log sender for OneSignal routes) until the owner enters keys. |
| Q2 | Use OneSignal for Ghana numbers, given that Ghana is not on OneSignal's SMS list (F4)? | Ghana stays on AppStract; the switch exists with the warning. |
| Q3 | May sign-in codes go through OneSignal (email codes and Ghana codes)? May codes go to non-Ghana numbers at all? | Both **off**. |
| Q4 | In-app as our own feed (recommended) or OneSignal In-App Messages? | Own feed (N11). |
| Q5 | International SMS daily cap and countries. | Off; cap 100/day; the 38 prefixes of F4. |
| Q6 | Approve the privacy notice that email addresses and phone numbers (and push subscriptions) go to OneSignal, Inc. (US) when OneSignal routes are on. | Privacy page text of `design-tokens.md` §9.7; nothing goes to OneSignal until keys are entered. |
| Q7 | Staff web push needs a second OneSignal app on `app.ebaarhomes.com` (F9). Create it? | Optional; staff push hidden without `adminAppId`. |
| Q8 | OneSignal plan: the free plan allows 1 Event Stream and 1 000 events a month (F6). Upgrade if volume grows? | Free plan; the reconcile job covers missed events. |

### 16.11 Deploy and rollout (NT-16, orchestrator only)

1. **Before deploying:** nothing to set in Vercel (§16.7). Neon backup branch `pre-notifications-<YYYYMMDD>`; record its id in `docs/status/L13.md`.
2. **Migrate:** `mise run migrate:production` (0021 then 0022; additive; 0022 inserts the storefront's default `notification_settings` row, which reproduces today's routing: Plunk email, AppStract Ghana SMS, everything else off).
3. **Deploy** API → admin → web (`deploy:*`). Old admin and web keep working (all API changes additive).
4. **Verify the API:** `/health` unchanged and green; `GET /v1/integrations` lists four providers; `GET /v1/notifications/settings` returns the defaults; `/internal/cron/tick` lists `notifications.reconcile` and `notifications.purge` with `ok`.
5. **AppStract webhook (with the owner):** register `https://api.ebaarhomes.com/v1/public/webhooks/appstract-sms` with events `message.sent`, `message.delivered`, `message.failed`, `balance.low`, `sender_id.updated` (AppStract dashboard or `POST /v1/webhooks`); the owner pastes the `whsec_` secret into Admin → Integrations → AppStract → Delivery webhook; send a test SMS to the owner's phone; the log detail shows `SENT` then `DELIVERED` with segments and cost.
6. **OneSignal (only after Q1):** owner enters keys and ids; email test to the owner; push test to the owner's admin browser; Event Stream created with the URL, header and body of `providers.md` §11.6; international SMS stays off unless the owner turned it on (then one test to the owner's non-Ghana number, if any).
7. **DNS:** for OneSignal email, add only the SPF/DKIM/DMARC records OneSignal lists (TXT/MX/`_domainkey`), never a tracking CNAME (§16.5).
8. **Smoke** §16.12 steps 1–9 on production with the owner's account and a test guest.

Rollback: revert deploys in reverse order (schema additive; old code ignores the new tables and columns); set every switch back to the defaults; disable the OneSignal row (`DELETE /v1/integrations/onesignal`); remove the AppStract webhook endpoint in AppStract.

### 16.12 Verification and demo script (local, seeded by NT-15)

1. Web sign-up phone field: Ghana is preselected; typing `0241234567` shows `024 123 4567`; pasting `+44 7700 900123` switches the country to United Kingdom and shows `07700 900123`; submitting stores `+447700900123`; `12` shows "This number is too short for Ghana."
2. The phone-code sign-in tab offers codes only for the prefixes in `smsCodeCountries` (Ghana by default) and says "SMS codes work for Ghana mobile numbers. Use email instead." for others.
3. Admin → Integrations (owner): Overview tiles, Providers (four cards), Routing matrix (all defaults), Delivery log, at 360 and 1440 px. As a manager: read-only; as support: no Integrations entry and `403` from the API. The owner and staff also open Messages (`/messages`, the L14 inbox; `/chat` redirects there).
4. Routing: switch email to OneSignal without keys → the Routing tab shows "OneSignal is not live: Plunk is used instead" (fallback on) → booking request email still goes through Plunk (log sender locally) and the log row shows two attempts (`onesignal` skipped, `plunk` logged).
5. AppStract webhook: with `webhookSecret` set to the fixture secret of `providers.md` §12.5 and a seeded attempt `msg_test_1`, POST the fixture body with a header computed from that secret (the curl line in `docs/status/L13.md`, written by NT-09) → the log detail shows `DELIVERED`, segments, cost; the same event again → no change; a bad signature → `401`.
6. Route preview: `+447700900123` with International SMS off → `blocked: international_off`; on with cap 0 → `daily_cap`; `+233241234567` → AppStract.
7. Bell: confirm a seeded request as staff → the guest's web bell shows 1 unread "Booking EB-… is confirmed"; opening marks it read; the staff bell shows "New booking request" when a guest requests.
8. Account → Notifications: switch SMS for Reviews off → a review request sends email only; booking emails show "Always on".
9. Push (only with OneSignal keys, local apps allowing localhost): turn on browser notifications → a staff confirm produces a browser notification; sign out → the subscription is revoked.
10. Old flows (§13.9, §14.9) still pass.

### 16.13 Risks

| Risk | Mitigation |
|---|---|
| OneSignal does not deliver to Ghana (F4) | Ghana stays on AppStract by default; the switch warns; definite refusals fall back. |
| RCS never approved, or not available in a country | Nothing to change: OneSignal sends SMS; the log shows `SMS`; the owner sees `deliveredVia` counts. |
| Event Stream free-plan limit or stream auto-disabled | Reconcile job polls both providers; the Webhooks panel shows "last event received". |
| OneSignal CDN SDK changes under v16 | Loaded only on opt-in; push failures do not affect email/SMS; the service worker file is one line; a broken SDK only hides the push switch (feature-detect). |
| International SMS cost spikes | Off by default; caps; allow-list; `error` log line on every cap hit. |
| Large refactor of `notifications/service.rs` collides with L11 | NT-07 starts after GE-13 merges (`depends_on`); append-only rules (§16.14). |
| Phone component regressions in auth forms | NT-05/NT-06 wait for UX-04, UX-01 and SEC-02; browser checks at 360/1440 px; node tests for `phone.ts`. |
| Privacy page drifts | NT-15 writes it after every L13 card merges, from `data-model.md` §12 and `providers.md` §11. |

### 16.14 Lane L13 order (waves; at most 4 PRs open across all lanes)

```
Wave 0  NT-00 plan, contracts, cards (this PR)
Wave 1  NT-01 phone helpers + PhoneInput        NT-02 db migrations 0021–0022 + enums     NT-03 connectors: OneSignal client, AppStract signature + lookup
Wave 2  NT-04 OneSignal integration + routing settings + capabilities    NT-05 web phone fields    NT-06 admin phone fields
Wave 3  NT-07 dispatch, fallback, OneSignal senders, OTP routing          NT-08 in-app feed, preferences, push subscriptions (API)
Wave 4  NT-09 webhooks, reconcile + purge jobs, delivery log v2           NT-10 web bell, notifications page, push opt-in   NT-11 admin bell, notifications page, staff push
Wave 5  NT-12 event fan-out (in-app + push + new events)                  NT-13 admin integrations: overview, providers, test dialog
Wave 6  NT-14 admin integrations: routing matrix, route check, delivery log
Wave 7  NT-15 seed, demo data
Wave 8  NT-16 production rollout (orchestrator)
```

| Card | Wave | Work | Depends on |
|---|---|---|---|
| NT-01 | 1 | `@superhost/validation` phone helpers, `@superhost/ui` `PhoneInput`, `libphonenumber-js` 1.13.16 in the catalog | – |
| NT-02 | 1 | migrations 0021–0022, Rust enum variants with explicit arms, schema tests | – |
| NT-03 | 1 | `connectors::onesignal`, `appstract_sms::{verify_webhook_signature, get_message}`, send-answer parsing of segments/cost | – |
| NT-04 | 2 | OneSignal provider settings + test, AppStract `webhookSecret`, registry secrets for webhooks, `notification_settings` API + route preview, pure `routing::plan`, capabilities | NT-02, NT-03 |
| NT-05 | 2 | web forms on `PhoneInput` | NT-01, UX-04, SEC-02 |
| NT-06 | 2 | admin forms on `PhoneInput`; messages files at `apps/admin/features/messages/components/**` (L14 MS-02) | NT-01, UX-01, SEC-02, MS-02 |
| NT-07 | 3 | `dispatch` (attempt rows, fallback rules, caps), OneSignal email/SMS senders, every existing send and `/internal/otp` through it | NT-04, GE-13 |
| NT-08 | 3 | in-app feed, preferences, push subscriptions and push status routes, `validation/notifications.ts` | NT-04 |
| NT-09 | 4 | both webhooks, status machine, `notifications.reconcile` + `notifications.purge`, log list v2, log detail, stats | NT-07 |
| NT-10 | 4 | web bell, `/account/notifications`, browser push opt-in, service worker, sign-out revoke | NT-08, NT-05, GE-16 |
| NT-11 | 4 | admin bell, `/notifications`, staff push, service worker | NT-08, NT-06, GE-14, GE-19, UX-02, MS-02 |
| NT-12 | 5 | `events.rs` catalogue, `fanout::emit` (in-app + push + preferences), push sender, new triggers (payment received, quote ready, review submitted, balance low, sender id) | NT-07, NT-08, NT-09, GE-10, GE-11 |
| NT-13 | 5 | integrations page shell, Overview, Providers (incl. OneSignal and AppStract webhook), test dialog | NT-01, NT-04, NT-09 |
| NT-14 | 6 | Routing matrix and switches, Check a route, Delivery log with detail sheet | NT-13 |
| NT-15 | 7 | seed (settings, attempts with history, in-app rows), demo notes | NT-10, NT-11, NT-12, NT-14 |
| NT-16 | 8 | production rollout (orchestrator) | NT-15 |

A card may start as soon as its `depends_on` are merged, even if its wave has not started, as long as no more than 4 PRs are open. External waits: **NT-07 after GE-13** (both edit `notifications/{service,email,sms,repo}.rs`); **NT-05 after UX-04 and SEC-02** (web auth and account); **NT-06 after UX-01, SEC-02 and MS-02** (admin reservation form, auth and settings; its messages files are `features/messages/components/**`); **NT-10 after GE-16** (web header menus and sign-out button); **NT-11 after GE-14, GE-19, UX-02 and MS-02** (admin shell and nav; MS-02 changes `app-shell.tsx`); **NT-12 after GE-10 and GE-11** (reviews and payments call sites). The §9.7 privacy text (`design-tokens.md` §9.7) is no longer NT-15's; PR-11 owns it (§17).

**Shared files.** Append-only (rebase, keep every entry, insert at the documented place, never reorder): `backend/crates/superhost/src/features/notifications/mod.rs` (module list), `features/notifications/routes.rs` (route list, in the `api.md` §32.12 order), `src/jobs/registry.rs` (job order of `api.md` §26 + §32.11), `frontend/packages/validation/src/index.ts`, `frontend/packages/ui/src/index.ts`, `docs/status/L13.md`. Ordered by `depends_on` (never two cards of one wave): `notifications/{otp,error,sent}.rs` NT-02 → NT-07; `notifications/{service,email,sms,repo,dto,onesignal}.rs` NT-07 → NT-09 (log list moves to `log_view.rs`) → NT-12; `notifications/webhooks.rs` NT-09 → NT-12; `integrations/**` NT-02 → NT-04 only; `features/public/**` NT-04 only; `frontend/packages/validation/src/integrations.ts` NT-13 → NT-14; `apps/admin/features/integrations/**` and `app/(app)/settings/integrations/**` NT-13 → NT-14; `validation/src/notifications.ts` NT-08 only; `apps/admin/features/shell/**` NT-11 only; `apps/web/features/auth/capabilities.ts`, `features/account/**` and `app/(account)/account/**` NT-05 → NT-10; `apps/web/features/marketing/components/{nav,nav-menu,account-menu}.tsx` NT-10 only; `frontend/pnpm-workspace.yaml` catalog and `pnpm-lock.yaml` NT-01 only.

**Migrations:** only NT-02 adds migrations (0021, 0022). A later schema need is a request in `docs/status/requests-L13.md` and a new numbered file owned by a follow-up card.

Gate **G10 Notifications** = NT-01..NT-15 merged, §16.12 passing locally, NT-16 steps 4–8 passing on production.

## 17. Admin operations, finance and utilities (lane L14)

Owner items (2026-12-02): one admin inbox for chats and the contact form; analytics that work on phones; finance per currency; bills and repairs next to maintenance; sign-in device visibility and protection; privacy pages that say what is stored. Card table, branches and gates were in `docs/status/L14.md`, removed once every card merged (see the git history; 35 cards: the new MS-, FN-, UT-, AN-, PR- and UX-06 cards, plus the UX, SEC and NT cards of this batch). `PR-10` and `PR-11` avoid `PR-01`/`PR-02` (the L7 PR workflow). Process: AGENTS.md §9 (branch and PR per card, Haiku 5.5 codes, a fresh Opus 5.5 (medium) review per head). Contracts: `data-model.md` §9.1 and §13, `api.md` §33–§35, `design-tokens.md` §8.8, §8.9 and §10, and the legal copy in `design-tokens.md` §10.5–§10.6 (written by PR-10 and PR-11).

### 17.1 Decisions

1. **One inbox (MS-02).** `/messages` holds the tabs `Chats` (default) and `Contact form`; a thread is `/messages/chat/[id]`, settings `/messages/settings`. `/chat`, `/chat/[id]` and `/chat/settings` are permanent redirects, so the `{adminUrl}/chat` links in the digest email and SMS keep working. The sidebar's `Chat` item goes; `Messages` takes its place and carries the waiting badge.
2. **Admin chat (MS-01).** The GE-26 web behaviour is copied into `apps/admin/features/chat/` (apps never import each other, AGENTS §2.7): stick within 80 px of the bottom, a NEW MESSAGE pill, folded automatic replies, Enter/Shift+Enter with the IME guard, `visualViewport` on phones, two panes from 1024 px.
3. **Analytics on phones (AN-01, refined by AN-03).** Tiles in 2 columns from 360 px, 3 from `md`, 6 from `xl`; the tab bar scrolls in its own container; each report uses one paper surface with compact divided rows. Simple reports keep a visible table header; dense Homes and Finance reports use labelled two-column rows on phones, with their table headers retained for assistive technology. Wider tables scroll inside their keyboard-reachable region. Existing tokens only; `StatTile` and `BarChart` gain additive props.
4. **Notifications (NT-01…NT-16) keep their scope.** The owner defaults of §16.10 stand. This section changes only the NT-06 path and dependencies, the NT-11 order, and the NT-15 dependencies and privacy text (§16.14).
5. **Devices (SEC-01, SEC-02).** Each person sees only their own sessions (IP and device; sign out one or all). No team-wide IP view. New-device codes are a per-user switch for password sign-ins, with a 30-day trusted browser. A custom Better Auth plugin `deviceTrust`, not `twoFactor` (it needs a password, so phone-only guests could not use it).
6. **Finance (FN-01, FN-02).** `GET /v1/analytics/finance` (`api.md` §34). The Payments tab becomes Finance (`?tab=payments` maps to `finance`). Per currency: collected, refunds, net revenue, running costs, net after costs, losses, missed, outstanding, payment volume, success rate and average booking value, with breakdowns by property and by cost category. Currencies are never summed. `/v1/analytics/payments` is unchanged.
7. **Bills and repairs (UT-01, UT-02).** `app.expenses` (migration 0023, `data-model.md` §13) and `/v1/expenses` (`api.md` §33). `/maintenance` gets the tabs `Tickets` and `Bills & repairs`; the nav label becomes `Maintenance & bills`. Only expenses count in Finance; a ticket's `costMinor` never does. Roles: O/A/M create and edit, O/A delete, S/C/X get `403`.
8. **Privacy and terms (PR-10, PR-11).** PR-10 covers sign-in security and supplier records. It ships after SEC-02 and UT-02, because Better Auth already stores session IPs (`advanced.ipAddress.ipAddressHeaders`) and the page does not say so. PR-11 covers messages, SMS, OneSignal, push and in-app, and takes over the `design-tokens.md` §9.7 text. Both pages get final copy that the owner approves on the PR. This supersedes the "no privacy change" lines of SEC-01 and SEC-02.
9. **Responsive review (UX-06).** Every UI card checks 360, 768 and 1440 px (NT-13 and NT-14 also 1024) and records `document.documentElement.scrollWidth` against the viewport in the PR body. UX-06 re-checks every page the batch changed and fixes only what fails.

### 17.2 Waves (at most 4 PRs open; a card starts when its `depends_on` have merged)

```
Wave 0  FN-00 plan, contracts, cards (this PR)
Wave 1  UX-02, UX-03, NT-01, NT-02, NT-03, MS-01, AN-01
Wave 2  MS-02, SEC-01, NT-04, UT-01
Wave 3  UT-02, FN-01, SEC-02, NT-07
Wave 4  FN-02, NT-08, NT-05, NT-06, PR-10
Wave 5  NT-09, NT-10, NT-11, FN-09 (orchestrator rollout)
Wave 6  NT-12, NT-13
Wave 7  NT-14
Wave 8  NT-15, PR-11, UX-06
Wave 9  NT-16 (orchestrator rollout)
Wave 10 AN-02 (analytics reporting workspace redesign; after AN-01)
Wave 11 GD-01 (exclude the internal bootstrap identity from guest listings)
Wave 12 AN-03 (compact responsive analytics report tables; after AN-02)
```

Can ship alone after FN-00: UX-02, UX-03, MS-01 then MS-02, AN-01, SEC-01 then SEC-02 (needs the auth migration), NT-01. UT-01 waits for NT-02 (migration order) and reaches production only with FN-09. FN-01 waits for UT-01; FN-02 waits for FN-01 and AN-01. AN-02 follows AN-01; GD-01 follows AN-02; AN-03 refines report tables after AN-02. PR-10 waits for SEC-02 and UT-02. PR-11 waits for NT-12 and NT-14. NT-16 goes last.

### 17.3 FN-09 rollout (orchestrator only)

1. Record a Neon backup branch of production before anything runs.
2. Apply migrations 0021, 0022 and 0023 in that order (`migrate:production`).
3. Run `pnpm --filter @superhost/admin auth:migrate` against production (additive, `public` schema, the SEC-02 plugin tables).
4. Deploy the API, then the admin app, then the web app.
5. Smoke test: `/v1/integrations` renders on the old integrations page with four providers; OTP sign-in by email and by SMS; the Finance tab; a new expense; `/chat` redirects to `/messages`; the sessions list.
6. If OTP email or SMS sign-in fails, roll back: remove the plugin from the shared Better Auth config (the tables stay unused).

### 17.4 Top risks

| Risk | Mitigation |
|---|---|
| 0023 sits behind NT-02, so bills and finance reach production only with 0021 and 0022 | FN-09 applies 0021–0023 together; NT-04's acceptance requires the pre-NT-13 integrations page to render four providers. |
| Auth changes on the one shared Better Auth config (SEC-01 hook, SEC-02 plugin, `auth:migrate`) can lock out both apps | Switch off by default, additive migration, Neon branch first, browser checks in both apps, rollback by removing the plugin. |
| Critical path and cap: 32 cards at 4 open PRs on the NT-02 → 04 → 07 → 09 → 12/13 → 14 → 15 → 16 chain; OneSignal RCS approval takes 8–16 weeks (vendor side) | One writer per shared file per wave (`docs/status/L14.md`); push and in-app follow PR-11 and NT-16. |
| Privacy text lags the features; session IPs are stored and undisclosed today | PR-10 ships in wave 4 as planned. |
| Totals mixing currencies | Every total is per currency; a formatter test refuses to add currencies (FN-02). |

### 17.5 Deferred (not in this batch)

Paystack fee capture (migration 0024, FN-03; `payment_attempts.fees_minor`), expense receipt uploads (needs an `uploads` entity type), recurring bills and per-property budgets, CSV export of finance and expenses, an owner view of every team member's sessions, an org-wide "require a new-device code for all staff" switch, moving the chat helpers into a shared package, and RCS approval (vendor side).
