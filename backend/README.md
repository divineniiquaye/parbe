# API (`backend/`)

Rust resource server. It verifies Better Auth EdDSA tokens, enforces roles and organization scope in services, and stores data in the `app` schema of PostgreSQL. It never issues tokens and never reads a role from one. Contracts: `docs/contracts/api.md` and `docs/contracts/data-model.md`.

## Layout

```
crates/domain      superhost-domain: error envelope, cursors, currency, dates (no I/O)
crates/superhost   auth, authz, audit, calendar guard, features/*, migrations, bins
crates/api         superhost-api: Axum binary, /health, /v1 routes, error normalization
crates/connectors  Plunk (email), AppStract (SMS), OneSignal (push, SMS/RCS) and Paystack (payments) clients
```

Each feature under `crates/superhost/src/features/<name>/` has `routes`, `service`, `repo` (SQL only), `dto` and `error`. Services take an `Actor` (user, org, role). Every write runs in one transaction with one `audit::write` row.

## Configuration

Copy `.env.example` to `.env.local` (gitignored) and fill it in. Every variable is documented there.

Missing database or JWKS settings do not stop the API from booting. `/health` reports the database as `unavailable`, and `/v1` returns `500 INTERNAL_ERROR` until the configuration is complete.

## Local database and tests

From the repository root, `mise run db:up`, `mise run migrate:local` and `mise run seed:local` do the setup. Tests need `DATABASE_URL` pointing at a server where the test user can create databases. Each `#[sqlx::test]` gets a fresh database with the migrations applied.

The seed reads the Better Auth demo users by email, so run `pnpm --filter @superhost/admin seed:auth` from `frontend/` first.

## Commands

Run these through `mise run`, which is what CI runs: `check:backend`, `test:backend`, `build:backend`, `dev:api`, `migrate:local`, `seed:local`.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p superhost-api                  # http://localhost:8080
cargo run -p superhost --bin migrate        # schema, on DATABASE_URL_UNPOOLED
cargo run -p superhost --bin seed
```

## Build cache

Rust compiles through kache, configured in the root `mise.toml`. Use one `target/` per worktree and never share or set `CARGO_TARGET_DIR`. `mise run cache:doctor` checks that kache is active. The 20 GiB budget is enforced only while the kache daemon runs (`mise run cache:daemon`). `kache init` is never run.

## Deploy

`Dockerfile.vercel` builds `superhost-api`, `migrate` and `seed` on `rust:1.99-bookworm` and runs `superhost-api` on `debian:bookworm-slim` with `PORT=80`. `vercel.json` sets the container framework and a five-minute cron to `/internal/cron/tick`. Migrations run before the API is deployed, never on startup. Only the orchestrator runs `vercel` commands or touches production data.

## Security notes

- **Outbound iCal fetches** are https only. Each host is resolved through the SSRF guard, which refuses private, loopback, link-local and other special-purpose addresses before the connection is made. The client uses no proxy and follows no redirects. One 10 s budget covers DNS, body and redirects, and the body is capped at 2 MiB. A 200 response that is not an iCalendar fails the sync with `502` and changes nothing.
- **Blob binaries never pass through the API.** Only metadata is stored, after the blob host, pathname, content type and size are checked. The URL must name the same pathname with no query, fragment, credentials or port, so it cannot point at another organization's blob.
- **Accepted risk, not closed.** Invitations are accepted at onboarding only when the token's `emailVerified` claim is `true`. `POST /v1/org/invitations` adds an existing `app.users` row directly, and that row's verification state is not stored. See `docs/status/requests-L2.md`.
