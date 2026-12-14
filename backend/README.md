# API

The Rust resource server. It verifies Better Auth access tokens, enforces roles and organization scope in the
service layer, and stores data in the `app` schema of PostgreSQL. It never issues tokens and never reads a role
from one.

The rules it follows are in [docs/architecture.md](../docs/architecture.md). Setup and deployment are in
[docs/operations.md](../docs/operations.md).

## Layout

```text
crates/domain   parbe-domain: error envelope, pagination, currency, dates, validation (no I/O)
crates/parbe    auth, authz, audit, config, db, extract, features/*, migrations, and the bins
crates/api      parbe-api: Axum binary, /health, the /v1 router, request ids, access log, error handling
```

Each feature under `crates/parbe/src/features/<name>/` has `routes`, `service`, `repo` (SQL only), `dto` and
`error`. Services take an `Actor`. Every write runs in one transaction with one `audit::write` row.

Current features: `identity` (the signed-in person and onboarding), `orgs` (organization settings, members,
invitations) and `audit_log` (the audit feed).

## Configuration

Copy `.env.example` to `.env.local` (gitignored) and fill it in. Every variable is documented there.

Missing database or JWKS settings do not stop the API from booting. `/health` reports the database as
`unavailable`, and authenticated routes fail until the configuration is complete.

## Database and tests

```sh
mise run db:up           # PostgreSQL 17 on 127.0.0.1:5433
mise run migrate:local   # Rust migrations, then Better Auth tables
mise run test:backend    # every test, against the local database
```

Tests use `#[sqlx::test]`: each gets a fresh database with every migration applied. They need `DATABASE_URL` to
point at a server where the test user can create databases, and they fail rather than skip when it is
unreachable.

## Commands

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo run -p parbe-api                  # http://localhost:8080
cargo run -p parbe --bin migrate        # schema, on DATABASE_URL_UNPOOLED
cargo run -p parbe --bin seed           # demo organization
```

Run them through `mise run` where a task exists (`check:backend`, `test:backend`, `build:backend`, `dev:api`).

## Deployment

`Dockerfile.vercel` builds `parbe-api` on `rust:1.99-bookworm` and runs it on `debian:bookworm-slim`, listening
on `$PORT`. `vercel.json` sets the container framework. Migrations run as a separate step before the API is
deployed, never on startup.

## Security notes

- Tokens are verified with EdDSA against the JWKS. The issuer and audience must match configuration.
- Authorization runs in the service layer. A role comes from the membership in the organization named by
  `X-Org-Id`, not from the token.
- Log lines carry the request id, method, route template, status, latency and organization. Headers, cookies,
  query strings and the raw path are never logged.
- Audit rows redact values under the keys in `SENSITIVE_KEYS` (`crates/parbe/src/audit.rs`).
- **Accepted risk.** An invitation can be sent to any address. Whoever signs in with that address and a verified
  email joins the organization at onboarding, while the invitation is still pending. Revoke invitations that
  should not be used.
