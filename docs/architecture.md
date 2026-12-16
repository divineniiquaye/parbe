# Architecture

This is the reference for how the platform is built. It describes the code as it is, so a change to
the code that breaks a rule here should change this document in the same pull request.

## 1. Shape of the system

Three deployable units share one PostgreSQL database.

| Unit | Path | Role |
| --- | --- | --- |
| Public site | `frontend/apps/web` | Marketing and public pages, plus the account pages for signed-in users. |
| Admin app | `frontend/apps/admin` | The workspace: onboarding, dashboard, team, audit log and settings. Owns sign-in, sign-up and email verification through Better Auth. |
| API | `backend/crates/api` (with `backend/crates/parbe`) | A Rust resource server. It verifies access tokens, enforces roles and organization scope, and owns the `app` schema. |

The browser never calls the Rust API. Server-side code in the Next.js apps obtains a short-lived access
token from Better Auth and forwards the request. Each app holds its own server secrets.

## 2. Data ownership

- **`public` schema**: Better Auth tables (users, sessions, accounts, verification codes, JWKS keys). The
  auth tooling creates and migrates them. Rust never writes here.
- **`app` schema**: everything the Rust API owns. Created by `backend/crates/parbe/migrations`, applied by
  the `migrate` binary, never on API startup.

### Tables in `app`

| Migration | Tables | Notes |
| --- | --- | --- |
| `0001_init.sql` | enums and a timestamp trigger | `member_role` (owner, admin, member), `invitation_status` (pending, accepted, revoked). |
| `0002_identity_orgs.sql` | `users`, `organizations`, `members`, `invitations` | `users` mirrors Better Auth users by `auth_user_id`. One membership per user per organization. One pending invitation per organization and email, enforced by a partial unique index. Emails are stored lowercase. |
| `0003_audit_log.sql` | `audit_log` | One row per write, written in the same transaction as the write. |

Migrations are append-only once committed. To change the schema, add a new numbered file.

## 3. Identity and sessions

1. A person signs in through the admin app (email one-time code, via Better Auth's `emailOTP` plugin).
2. Better Auth issues an EdDSA-signed access token through its `jwt` plugin. The public keys are served
   at a JWKS endpoint.
3. The admin app asks Better Auth for a token and sends it to the Rust API as a bearer token, with an
   `X-Org-Id` header that names the organization being acted on.
4. The API verifies the signature against the JWKS, checks the issuer and audience, and maps the token's
   subject to an `app.users` row. The row is upserted from the token's name and email on each request.
5. The API then looks up the caller's membership in the named organization. **The role comes from the
   membership, never from the token.** A token that claims `owner` is treated as whatever the membership
   says.

A request without a valid token gets `401`. A caller who is not a member of the named organization gets
`403`. A missing or malformed `X-Org-Id` gets `400`.

Invitations are matched on a verified email only. A person with a verified email sees a count of their
pending invitations (`GET /me`) and joins those organizations when they complete onboarding (`POST /onboarding`).
An unverified email sees no invitations and accepts none.

Email delivery is an extension point. Invitations are recorded without an email being sent, and the auth
layer refuses to send codes in production until a mail sender is configured.

## 4. Tenancy and roles

Every organization-scoped row carries `org_id`. Every query in `repo` modules filters by it, including
reads, so a missing filter in one place cannot leak another organization's data.

| Role | Can |
| --- | --- |
| owner | Everything in the organization: settings, roles, members, invitations. Grants the owner and admin roles. |
| admin | Invites and removes members, and reads the team and audit log. Invites members only, never owners or admins. |
| member | Reads the organization, sees their own role. |

Rules enforced in the service layer:

- An organization always has at least one owner. The last owner cannot step down or leave. The API answers
  with a `422` business rule named `last_owner`.
- Only owners grant the owner or admin roles, and an admin cannot change an owner.
- Revoking an invitation and removing a member are scoped to the caller's organization. A foreign id
  answers `404`, not `403`, so ids from other organizations are not revealed.

## 5. Request flow in the API

The API crate builds the router, nests the `parbe` routes under `/v1`, and wraps them in middleware in this
order, outermost first:

1. Request id (`X-Request-Id`): kept when the caller sends a UUID v4, otherwise generated. Echoed on every
   response, and named in the `details` of error envelopes.
2. Access log: one line per request with the id, method, route template, status, latency and
   organization. Headers, cookies, query strings and the raw path are never logged.
3. Panic catch: a panic becomes a generic `500`.
4. CORS, from `API_CORS_ORIGINS`.
5. Rate limit, on `/v1` only: a sliding window, from `API_RATE_LIMIT_REQUESTS` and
   `API_RATE_LIMIT_WINDOW_SECONDS`. A request whose bearer token verifies is counted against its person (the token's
   subject), and its address is not counted, so people behind one proxy do not share a limit. Any other request
   is counted against its client: the peer address, or the first `X-Forwarded-For` address when `API_TRUST_PROXY=1`.
   Verification here makes no database call; the handler verifies again. A refused request gets `429 RATE_LIMITED`
   with a `Retry-After` header. The counters are per instance (`backend/crates/api/src/rate_limit.rs`); Better Auth
   keeps its own sign-in limits in the database.
6. Organization limit, inside the `Actor` extractor and not a middleware: the `X-Org-Id` organization is counted
   against `API_RATE_LIMIT_ORG_REQUESTS` only after the membership check, so a caller who is not a member cannot spend
   another organization's allowance. Refusals carry the same `429` and `Retry-After`. The limiter is
   `backend/crates/parbe/src/rate_limit.rs`.

A feature lives in `backend/crates/parbe/src/features/<name>/`:

- `routes.rs` parses the request and calls the service. It contains no business logic.
- `service.rs` takes an `Actor { user_id, org_id, role }`, checks authorization, and runs every write in one
  transaction with one `audit::write`.
- `repo.rs` holds SQL only, with `org_id` in every statement.
- `dto.rs` defines request and response shapes (camelCase on the wire).
- `error.rs` defines the feature's errors.

## 6. Responses and errors

Success returns the resource as JSON. Failure returns one envelope:

```json
{ "error": { "code": "VALIDATION_ERROR", "message": "Some fields are invalid.", "details": { "fields": { "name": "..." } } } }
```

| Status | Code | Meaning |
| --- | --- | --- |
| 400 | `VALIDATION_ERROR` | Bad input. Field errors appear under `details.fields`. |
| 401 | `UNAUTHENTICATED` | No valid token. |
| 403 | `FORBIDDEN` | The caller's role cannot do this. |
| 404 | `NOT_FOUND` | Not found, or belongs to another organization. |
| 409 | `CONFLICT` | Already exists, or already pending. |
| 422 | `BUSINESS_RULE` | A named rule was broken, such as `last_owner`. |
| 429 | `RATE_LIMITED` | This person, client address or organization is over its request limit. `Retry-After` gives the seconds to wait. |
| 502 | `UPSTREAM_ERROR` | A dependency failed. |
| 500 | `INTERNAL_ERROR` | Anything else. The message is generic; the detail is logged server-side. |

Database errors map by SQLSTATE: unique violation to `409`, foreign key, not-null and check violations to
`400`, a missing row to `404`, anything else to a generic `500`.

## 7. Audit log

Every write records one row: the action (`<entity>.<verb>`, such as `invitation.create`), the entity type
and id, the actor (null for system actions) and a `changes` object with `before` and `after`.

`audit::write` redacts values under sensitive keys before they are stored. The list lives in
`backend/crates/parbe/src/audit.rs` (`SENSITIVE_KEYS`) and matches in both snake_case and camelCase.
Redacted values are replaced with `***`; a null stays null, so an unset value remains visible.

Add a key to that list when a new feature stores a secret in a row that gets audited.

## 8. The frontend

Each app follows the same split:

- `apps/*/app` holds routes only: pages, layouts and route handlers. They import from features and do not
  contain logic.
- `apps/*/features/<name>/` holds the logic for one feature. Its `index.ts` is the public surface.
- Server actions return `{ ok: true, data }` or `{ ok: false, error }`, so forms handle failures without
  exceptions.
- Shared UI lives in `packages/ui`, brand assets in `packages/brand`, input schemas in `packages/validation`
  (Zod), and the Better Auth configuration in `packages/auth`.

Design tokens (colour, type and spacing) are CSS variables in `packages/brand/src/tokens.css` and
`base.css`. Components in `packages/ui` read those variables, so a restyle changes tokens, not components.
The visual rules (contrast, type scale, layout, component use and accessibility) are in
[DESIGN.md](../DESIGN.md), which is required reading before a UI change.

## 9. Configuration

Every variable is listed in the `.env.example` file of the package that reads it. Three rules apply:

- Secrets come from the environment only and are never sent to a browser. Only variables prefixed
  `NEXT_PUBLIC_` reach client code.
- `APP_ENV` fails closed. Only the exact values `development`, `preview` and `production` are accepted; unset,
  empty or misspelt values become `production`, so development-only behaviour runs only when it is set exactly.
- The API boots without a database and reports `db: unavailable` from `/health`. Authenticated routes fail
  until the configuration is complete.

See `docs/operations.md` for the full list and for deployment.

## 10. Adding a feature

1. Write the migration: a new numbered file in `backend/crates/parbe/migrations`, with constraints, an
   `org_id` column, and foreign keys to `app.organizations`.
2. Add `features/<name>/` with `routes`, `service`, `repo`, `dto` and `error`, and merge its router in
   `backend/crates/parbe/src/router.rs`.
3. Write each write as one transaction with one `audit::write`.
4. Add the route to the admin app as a `features/<name>` folder with a thin page in `app/`.
5. Add tests: integration tests in `backend/crates/parbe/tests` (one `#[sqlx::test]` per behaviour, with
   authorization cases) and unit tests beside the pure logic.
6. Update this document if the feature adds a rule, a table or a convention.
