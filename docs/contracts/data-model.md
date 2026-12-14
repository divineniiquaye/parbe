# Data Model Contract — Ebaar Homes (codebase `superhost`)

**Status:** frozen at G0; amended for the Ebaar Homes pivot (lane L10) in §9, which wins where it differs from §1–§8, and for guest engagement (lane L11) in §10, which wins over §1–§9, and for notifications (lane L13) in §12, which wins over §1–§11. Additive changes only (new column with a default, new index, new table, new enum value); migrations are append-only. A change request goes in `docs/status/requests-<lane>.md`.
**Database:** Neon PostgreSQL 16+ (`superhost-db`; the internal name stays, see `development-plan.md` §13.1).
**Schemas:** `public` — Better Auth (managed by the Better Auth CLI from **both** `apps/admin` and `apps/web`, §9.1). `app` — application data (SQLx migrations in `backend/crates/superhost/migrations/`).
**Money:** `bigint` minor units + `char(3)` ISO 4217 currency. Never floats.
**Dates:** stay dates are `date` (property-local calendar days, no time zone). Instants are `timestamptz` (UTC). Ranges are half-open `[start, end)`: a stay `check_in=2026-12-01, check_out=2026-12-04` occupies the nights of Dec 1, 2 and 3; another stay may check in on Dec 4.

---

## 1. Principles

1. **Tenant = organization.** Every `app` row except `users` carries `org_id`. Every query in a repo filters by `org_id`. A row from another org is reported as `404 NOT_FOUND`, never `403`.
2. **Identity is Better Auth's.** Rust never writes `public.*`. It upserts a mirror row in `app.users` keyed by `auth_user_id` (= JWT `sub` = `public."user".id`, which is **text**, not uuid). No cross-schema foreign keys. The single exception: the `seed` binary reads `public."user"` by email, read-only.
3. **Roles live in `app.members`**, never in the token.
4. **Overlap is a database constraint.** A property cannot have two active reservations, or two blocks, on the same night (exclusion constraints, §5). Reservation-vs-block overlap is enforced by the service under a property row lock (§5.3).
5. **Every write is audited** in the same transaction (`app.audit_log`). Secrets are redacted in audit payloads.
6. Primary keys are `uuid DEFAULT gen_random_uuid()` except `audit_log` (`bigint` identity).
7. `created_at`/`updated_at` are `timestamptz NOT NULL DEFAULT now()`; `updated_at` is maintained by trigger `app.set_updated_at()`.

---

## 2. `public` schema — Better Auth (not Rust's)

Created by `pnpm --filter @superhost/admin auth:migrate` (runs `pnpm dlx auth@1.7.28 migrate`; the old `@better-auth/cli` package is deprecated). Tables: `user`, `session`, `account`, `verification`, `jwks`. Column names follow Better Auth 1.7. `user.id` is `text`.

---

## 3. Migration files

| File | Contents |
|---|---|
| `0001_init.sql` | `CREATE SCHEMA IF NOT EXISTS app; CREATE EXTENSION IF NOT EXISTS btree_gist;` trigger function, all enums |
| `0002_identity_orgs.sql` | `users`, `organizations`, `members`, `invitations` |
| `0003_properties_listings.sql` | `properties`, `property_checklist_items`, `listings` |
| `0004_calendar.sql` | `reservations`, `blocks` + exclusion constraints |
| `0005_operations.sql` | `cleaning_tasks`, `cleaning_task_items`, `maintenance_tickets`, `ticket_comments` |
| `0006_uploads_audit.sql` | `uploads`, `audit_log` |

Migrations are applied by `cargo run -p superhost --bin migrate` (uses `DATABASE_URL_UNPOOLED`, falls back to `DATABASE_URL`). The API never migrates on startup. `_sqlx_migrations` lives in `public` (default search path); that is expected.

---

## 4. Enums and helpers (`0001_init.sql`)

```sql
CREATE SCHEMA IF NOT EXISTS app;
CREATE EXTENSION IF NOT EXISTS btree_gist;

CREATE TYPE app.member_role        AS ENUM ('owner','admin','manager','cleaner','maintenance');
CREATE TYPE app.invitation_status  AS ENUM ('pending','accepted','revoked');
CREATE TYPE app.channel            AS ENUM ('airbnb','vrbo','booking','direct');
CREATE TYPE app.property_kind      AS ENUM ('apartment','space');
CREATE TYPE app.space_type         AS ENUM ('pool','event_space','garden','rooftop','terrace','courtyard','meeting_room','studio','kitchen','other');
CREATE TYPE app.listing_status     AS ENUM ('active','paused','draft');
CREATE TYPE app.reservation_status AS ENUM ('tentative','confirmed','checked_in','checked_out','cancelled');
CREATE TYPE app.calendar_source    AS ENUM ('manual','ical');
CREATE TYPE app.ical_sync_status   AS ENUM ('ok','error');
CREATE TYPE app.cleaning_kind      AS ENUM ('turnover','adhoc');
CREATE TYPE app.cleaning_status    AS ENUM ('scheduled','in_progress','done','issue');
CREATE TYPE app.ticket_priority    AS ENUM ('low','medium','high','urgent');
CREATE TYPE app.ticket_status      AS ENUM ('open','in_progress','waiting','resolved');
CREATE TYPE app.upload_entity      AS ENUM ('property','listing','maintenance_ticket','cleaning_task');
CREATE TYPE app.upload_kind        AS ENUM ('image','document');

CREATE FUNCTION app.set_updated_at() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN NEW.updated_at = now(); RETURN NEW; END $$;
-- Every table with updated_at gets:
-- CREATE TRIGGER <table>_updated_at BEFORE UPDATE ON app.<table>
--   FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();
```

Rust maps each enum with `#[derive(sqlx::Type)] #[sqlx(type_name = "app.<name>", rename_all = "snake_case")]` and serde `rename_all = "snake_case"`.

---

## 5. Tables

### 5.1 Identity and tenancy (`0002`)

```sql
CREATE TABLE app.users (
  id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  auth_user_id  text NOT NULL UNIQUE,              -- public."user".id (text)
  email         text NOT NULL,                     -- stored lowercased
  name          text NOT NULL DEFAULT '',
  created_at    timestamptz NOT NULL DEFAULT now(),
  updated_at    timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX users_email_key ON app.users (email);

CREATE TABLE app.organizations (
  id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  name              text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
  is_personal       boolean NOT NULL DEFAULT false,
  default_currency  char(3) NOT NULL DEFAULT 'USD' CHECK (default_currency ~ '^[A-Z]{3}$'),
  timezone          text NOT NULL DEFAULT 'UTC',   -- IANA name, validated in service
  created_by        uuid NOT NULL REFERENCES app.users(id),
  created_at        timestamptz NOT NULL DEFAULT now(),
  updated_at        timestamptz NOT NULL DEFAULT now()
);
-- One personal org per user (onboarding idempotency).
CREATE UNIQUE INDEX organizations_personal_key ON app.organizations (created_by) WHERE is_personal;

CREATE TABLE app.members (
  id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id      uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  user_id     uuid NOT NULL REFERENCES app.users(id) ON DELETE CASCADE,
  role        app.member_role NOT NULL,
  created_at  timestamptz NOT NULL DEFAULT now(),
  updated_at  timestamptz NOT NULL DEFAULT now(),
  UNIQUE (org_id, user_id)
);
CREATE INDEX members_user_idx ON app.members (user_id);

CREATE TABLE app.invitations (
  id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id       uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  email        text CHECK (email = lower(email)),
  phone        text CHECK (phone ~ '^\+[1-9][0-9]{7,14}$'),
  role         app.member_role NOT NULL,
  status       app.invitation_status NOT NULL DEFAULT 'pending',
  invited_by   uuid NOT NULL REFERENCES app.users(id),
  accepted_at  timestamptz,
  created_at   timestamptz NOT NULL DEFAULT now(),
  updated_at   timestamptz NOT NULL DEFAULT now(),
  CHECK (num_nonnulls(email, phone) = 1)
);
CREATE UNIQUE INDEX invitations_pending_email_key ON app.invitations (org_id, email)
  WHERE status = 'pending' AND email IS NOT NULL;
CREATE UNIQUE INDEX invitations_pending_phone_key ON app.invitations (org_id, phone)
  WHERE status = 'pending' AND phone IS NOT NULL;
CREATE INDEX invitations_email_pending_idx ON app.invitations (email)
  WHERE status = 'pending' AND email IS NOT NULL;
CREATE INDEX invitations_phone_pending_idx ON app.invitations (phone)
  WHERE status = 'pending' AND phone IS NOT NULL;
```

Invariant (service): every organization keeps ≥1 `owner`.

**Pivot (§9.2):** Ebaar Homes is the single business. Exactly one organization has `is_storefront = true`. Onboarding no longer creates personal orgs, and personal orgs are no longer resolvable as an active org.

### 5.2 Properties and listings (`0003`)

```sql
CREATE TABLE app.properties (
  id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id           uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  kind             app.property_kind NOT NULL DEFAULT 'apartment', -- apartment or bookable space
  space_type       app.space_type,                                  -- pool, event_space, … for a space; null for an apartment
  name             text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
  address_line1    text NOT NULL DEFAULT '',
  address_line2    text NOT NULL DEFAULT '',
  city             text NOT NULL DEFAULT '',
  region           text NOT NULL DEFAULT '',
  postal_code      text NOT NULL DEFAULT '',
  country_code     char(2) CHECK (country_code ~ '^[A-Z]{2}$'),
  timezone         text NOT NULL DEFAULT 'UTC',
  bedrooms         smallint NOT NULL DEFAULT 1 CHECK (bedrooms >= 0),
  bathrooms        smallint NOT NULL DEFAULT 1 CHECK (bathrooms >= 0),
  half_bathrooms   smallint NOT NULL DEFAULT 0 CHECK (half_bathrooms >= 0),
  max_guests       smallint NOT NULL DEFAULT 2 CHECK (max_guests >= 1),
  check_in_time    time NOT NULL DEFAULT '15:00',
  check_out_time   time NOT NULL DEFAULT '11:00',
  wifi_name        text NOT NULL DEFAULT '',
  wifi_password    text NOT NULL DEFAULT '',     -- SENSITIVE
  door_code        text NOT NULL DEFAULT '',     -- SENSITIVE
  parking_info     text NOT NULL DEFAULT '',
  house_rules      text NOT NULL DEFAULT '',
  amenities        text[] NOT NULL DEFAULT '{}', -- free-form tags, lowercased, deduped by service
  notes            text NOT NULL DEFAULT '',
  archived_at      timestamptz,
  created_at       timestamptz NOT NULL DEFAULT now(),
  updated_at       timestamptz NOT NULL DEFAULT now(),
  UNIQUE (id, org_id)
);
CREATE INDEX properties_org_idx ON app.properties (org_id) WHERE archived_at IS NULL;

CREATE TABLE app.property_checklist_items (   -- the property's default turnover checklist
  id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id       uuid NOT NULL,
  property_id  uuid NOT NULL,
  position     integer NOT NULL CHECK (position >= 0),
  label        text NOT NULL CHECK (length(label) BETWEEN 1 AND 200),
  created_at   timestamptz NOT NULL DEFAULT now(),
  FOREIGN KEY (property_id, org_id) REFERENCES app.properties(id, org_id) ON DELETE CASCADE
);
CREATE INDEX checklist_property_idx ON app.property_checklist_items (property_id, position);

CREATE TABLE app.listings (
  id                   uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id               uuid NOT NULL,
  property_id          uuid NOT NULL,
  channel              app.channel NOT NULL,
  title                text NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
  external_url         text,                                 -- https only (service)
  nightly_price_minor  bigint NOT NULL DEFAULT 0 CHECK (nightly_price_minor >= 0),
  currency             char(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
  status               app.listing_status NOT NULL DEFAULT 'draft',
  ical_import_url      text,                                 -- https only (service)
  ical_export_token    text NOT NULL UNIQUE,                 -- 64 hex chars (two uuid v4 simple)
  last_synced_at       timestamptz,
  last_sync_status     app.ical_sync_status,
  last_sync_error      text,
  created_at           timestamptz NOT NULL DEFAULT now(),
  updated_at           timestamptz NOT NULL DEFAULT now(),
  UNIQUE (id, property_id),
  FOREIGN KEY (property_id, org_id) REFERENCES app.properties(id, org_id) ON DELETE CASCADE
);
CREATE INDEX listings_org_property_idx ON app.listings (org_id, property_id);
```

### 5.3 Calendar (`0004`)

Overlap is **per property** (all channel listings of one property share one physical calendar, which is the point of channel management).

```sql
CREATE TABLE app.reservations (
  id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id        uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  property_id   uuid NOT NULL,
  listing_id    uuid NOT NULL,
  source        app.calendar_source NOT NULL DEFAULT 'manual',
  external_uid  text,                                   -- iCal UID when source = 'ical'
  status        app.reservation_status NOT NULL DEFAULT 'confirmed',
  guest_name    text NOT NULL DEFAULT '',
  guest_email   text,
  guest_phone   text,
  guest_count   smallint NOT NULL DEFAULT 1 CHECK (guest_count >= 1),
  check_in      date NOT NULL,
  check_out     date NOT NULL,
  start_time     time,                               -- guest arrival/start, null on old rows
  end_time       time,                               -- guest departure/end, null on old rows
  same_day       boolean NOT NULL DEFAULT false,     -- a one-day space; check_out is the next day internally
  stay          daterange GENERATED ALWAYS AS (daterange(check_in, check_out, '[)')) STORED,
  total_minor   bigint CHECK (total_minor >= 0),
  currency      char(3) CHECK (currency ~ '^[A-Z]{3}$'),
  notes         text NOT NULL DEFAULT '',
  created_by    uuid REFERENCES app.users(id),          -- null for ical
  checked_in_at  timestamptz,
  checked_out_at timestamptz,
  cancelled_at   timestamptz,
  created_at    timestamptz NOT NULL DEFAULT now(),
  updated_at    timestamptz NOT NULL DEFAULT now(),
  CHECK (check_out > check_in),
  CHECK ((total_minor IS NULL) = (currency IS NULL)),
  CHECK ((source = 'ical') = (external_uid IS NOT NULL)),
  FOREIGN KEY (listing_id, property_id) REFERENCES app.listings(id, property_id) ON DELETE CASCADE,
  CONSTRAINT reservations_no_overlap
    EXCLUDE USING gist (property_id WITH =, stay WITH &&) WHERE (status <> 'cancelled')
);
CREATE UNIQUE INDEX reservations_ical_uid_key ON app.reservations (listing_id, external_uid) WHERE external_uid IS NOT NULL;
CREATE INDEX reservations_org_check_in_idx  ON app.reservations (org_id, check_in);
CREATE INDEX reservations_org_check_out_idx ON app.reservations (org_id, check_out);
CREATE INDEX reservations_property_stay_idx ON app.reservations USING gist (property_id, stay);

CREATE TABLE app.blocks (
  id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id        uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  property_id   uuid NOT NULL,
  listing_id    uuid NOT NULL,                          -- the listing it was created from
  source        app.calendar_source NOT NULL DEFAULT 'manual',
  external_uid  text,
  starts_on     date NOT NULL,
  ends_on       date NOT NULL,                          -- exclusive
  span          daterange GENERATED ALWAYS AS (daterange(starts_on, ends_on, '[)')) STORED,
  reason        text NOT NULL DEFAULT '',
  created_by    uuid REFERENCES app.users(id),
  created_at    timestamptz NOT NULL DEFAULT now(),
  updated_at    timestamptz NOT NULL DEFAULT now(),
  CHECK (ends_on > starts_on),
  CHECK ((source = 'ical') = (external_uid IS NOT NULL)),
  FOREIGN KEY (listing_id, property_id) REFERENCES app.listings(id, property_id) ON DELETE CASCADE,
  CONSTRAINT blocks_no_overlap EXCLUDE USING gist (property_id WITH =, span WITH &&)
);
CREATE UNIQUE INDEX blocks_ical_uid_key ON app.blocks (listing_id, external_uid) WHERE external_uid IS NOT NULL;
CREATE INDEX blocks_property_span_idx ON app.blocks USING gist (property_id, span);
```

**Cross-table rule (service, `calendar` guard):** every create/update of a reservation or block runs in one transaction that first executes `SELECT id FROM app.properties WHERE id = $1 AND org_id = $2 FOR UPDATE`, then checks the *other* table for overlap (`stay && $range` / `span && $range`), then writes. A Postgres `23P01` (exclusion_violation) from either constraint maps to `409 CALENDAR_CONFLICT`. Cancelled reservations never conflict.

### 5.4 Operations (`0005`)

```sql
CREATE TABLE app.cleaning_tasks (
  id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id            uuid NOT NULL,
  property_id       uuid NOT NULL,
  reservation_id    uuid UNIQUE REFERENCES app.reservations(id) ON DELETE SET NULL, -- one turnover per reservation
  kind              app.cleaning_kind NOT NULL,
  status            app.cleaning_status NOT NULL DEFAULT 'scheduled',
  scheduled_for     date NOT NULL,
  assignee_user_id  uuid REFERENCES app.users(id) ON DELETE SET NULL,
  notes             text NOT NULL DEFAULT '',
  issue_note        text NOT NULL DEFAULT '',
  started_at        timestamptz,
  completed_at      timestamptz,
  created_by        uuid REFERENCES app.users(id),
  created_at        timestamptz NOT NULL DEFAULT now(),
  updated_at        timestamptz NOT NULL DEFAULT now(),
  CHECK (kind = 'turnover' OR reservation_id IS NULL),       -- adhoc tasks have no reservation
  CHECK ((status = 'done') = (completed_at IS NOT NULL)),
  FOREIGN KEY (property_id, org_id) REFERENCES app.properties(id, org_id) ON DELETE CASCADE
);
CREATE INDEX cleaning_org_date_idx     ON app.cleaning_tasks (org_id, scheduled_for);
CREATE INDEX cleaning_assignee_idx     ON app.cleaning_tasks (assignee_user_id, status);

CREATE TABLE app.cleaning_task_items (
  id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id      uuid NOT NULL,
  task_id     uuid NOT NULL REFERENCES app.cleaning_tasks(id) ON DELETE CASCADE,
  position    integer NOT NULL CHECK (position >= 0),
  label       text NOT NULL CHECK (length(label) BETWEEN 1 AND 200),
  done        boolean NOT NULL DEFAULT false,
  done_at     timestamptz,
  done_by     uuid REFERENCES app.users(id),
  CHECK (done = (done_at IS NOT NULL))
);
CREATE INDEX cleaning_items_task_idx ON app.cleaning_task_items (task_id, position);

CREATE TABLE app.maintenance_tickets (
  id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id            uuid NOT NULL,
  property_id       uuid NOT NULL,
  title             text NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
  description       text NOT NULL DEFAULT '',
  priority          app.ticket_priority NOT NULL DEFAULT 'medium',
  status            app.ticket_status NOT NULL DEFAULT 'open',
  assignee_user_id  uuid REFERENCES app.users(id) ON DELETE SET NULL,
  vendor_name       text NOT NULL DEFAULT '',
  cost_minor        bigint CHECK (cost_minor >= 0),
  cost_currency     char(3) CHECK (cost_currency ~ '^[A-Z]{3}$'),
  reported_by       uuid NOT NULL REFERENCES app.users(id),
  cleaning_task_id  uuid REFERENCES app.cleaning_tasks(id) ON DELETE SET NULL, -- raised from a turnover
  resolved_at       timestamptz,
  created_at        timestamptz NOT NULL DEFAULT now(),
  updated_at        timestamptz NOT NULL DEFAULT now(),
  CHECK ((cost_minor IS NULL) = (cost_currency IS NULL)),
  CHECK ((status = 'resolved') = (resolved_at IS NOT NULL)),
  FOREIGN KEY (property_id, org_id) REFERENCES app.properties(id, org_id) ON DELETE CASCADE
);
CREATE INDEX tickets_org_status_idx ON app.maintenance_tickets (org_id, status, priority);
CREATE INDEX tickets_assignee_idx   ON app.maintenance_tickets (assignee_user_id, status);

CREATE TABLE app.ticket_comments (
  id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id          uuid NOT NULL,
  ticket_id       uuid NOT NULL REFERENCES app.maintenance_tickets(id) ON DELETE CASCADE,
  author_user_id  uuid NOT NULL REFERENCES app.users(id),
  body            text NOT NULL CHECK (length(body) BETWEEN 1 AND 5000),
  created_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ticket_comments_ticket_idx ON app.ticket_comments (ticket_id, created_at);
```

A turnover keeps its row if the reservation is later deleted (`SET NULL`). Reopening a `done` task (→ `in_progress` or `issue`) clears `completed_at`.

### 5.5 Uploads and audit (`0006`)

```sql
CREATE TABLE app.uploads (
  id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id         uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  entity_type    app.upload_entity NOT NULL,
  entity_id      uuid NOT NULL,                 -- polymorphic; existence + org checked in service
  kind           app.upload_kind NOT NULL,      -- derived from content_type
  url            text NOT NULL UNIQUE,          -- https://<store>.public.blob.vercel-storage.com/...
  pathname       text NOT NULL,                 -- org/<orgId>/<entityType>/<entityId>/<name>
  content_type   text NOT NULL,
  size_bytes     bigint NOT NULL CHECK (size_bytes > 0 AND size_bytes <= 26214400),
  original_name  text NOT NULL DEFAULT '',
  caption        text NOT NULL DEFAULT '',
  uploaded_by    uuid NOT NULL REFERENCES app.users(id),
  created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX uploads_entity_idx ON app.uploads (org_id, entity_type, entity_id, created_at);

CREATE TABLE app.audit_log (
  id             bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  org_id         uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  actor_user_id  uuid REFERENCES app.users(id) ON DELETE SET NULL,  -- null = system (ical sync)
  action         text NOT NULL,          -- '<entity>.<verb>', e.g. 'reservation.check_out'
  entity_type    text NOT NULL,          -- 'property' | 'listing' | 'reservation' | ...
  entity_id      uuid,
  changes        jsonb NOT NULL DEFAULT '{}'::jsonb,  -- {"before":{...},"after":{...}} redacted
  created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX audit_org_created_idx ON app.audit_log (org_id, created_at DESC, id DESC);
CREATE INDEX audit_entity_idx      ON app.audit_log (org_id, entity_type, entity_id);
```

Allowed content types: `image/jpeg`, `image/png`, `image/webp`, `image/heic` (kind `image`, ≤15 MiB); `application/pdf` (kind `document`, ≤25 MiB).

---

## 6. Audit actions

`org.update`, `member.add`, `member.update_role`, `member.remove`, `invitation.create`, `invitation.revoke`, `invitation.accept`, `property.create|update|archive`, `checklist.replace`, `listing.create|update|delete|rotate_token`, `ical.sync`, `reservation.create|update|check_in|check_out|cancel`, `block.create|delete`, `cleaning.create|update|status|item`, `ticket.create|update|comment`, `upload.create|delete`.

Added by §9 (L10): `property.website` (website fields or publish/unpublish), `upload.update` (caption, `isPublic`, `position`), `booking.request`, `booking.cancel` (guest), `reservation.confirm`, `reservation.decline`, `reservation.expire` (system, actor null), `integration.update|disable|test` (field names only, never values). Audit rows for guest actions carry the storefront `org_id` and the guest's `app.users.id` as actor.

Added by §10 (L11): `guest.restrict`, `guest.lift` (entity `guest_restriction`), `review.request`, `review.submit`, `review.hide`, `review.unhide`, `chat.close`, `chat.reopen`, `chat_bot_answer.create|update|delete`, `chat_canned_reply.create|update|delete`, `refund.record`, `refund.update` (system: refunds are recorded from Paystack, never created here), `payment_attempt.abandon` (system, one row per run with the count), `retention.purge` (system, one row per job run). Chat messages, analytics events and the other records of §10.1.2 are not audited.

Added by §13 (L14): `expense.create`, `expense.update`, `expense.delete` (entity `expense`, §13.4).

Redaction: in `changes`, `wifi_password` and `door_code` values are replaced with `"***"` (key kept so "changed" is visible). Guest email/phone are kept (org-internal).

---

## 7. Authorization summary (enforced in services)

| Role | Sees | Writes |
|---|---|---|
| owner | everything in org | everything; only role that can grant/revoke `owner`/`admin`, edit org settings or integrations |
| admin | everything in org | all operations and team management for managers, cleaners and maintenance; cannot touch an owner/admin, grant owner/admin, edit org settings or integrations |
| manager | everything in org | all operations; cannot change team roles or remove members, edit org settings or integrations |
| cleaner | property basics; property secrets only while assigned a non-`done` cleaning task at that property; own cleaning tasks; tickets they reported | status/checklist/photos of own tasks; create tickets |
| maintenance | property basics (no secrets); tickets assigned to or reported by them | status/vendor/cost/comments/photos on assigned tickets; create tickets |
| support *(L11, §10.8)* | properties and listings without secrets, calendar, reservations, contact messages, chat, reviews, tickets they reported | confirm/decline website requests, check in/out, request and moderate reviews, chat replies and bot answers, contact message status, create tickets; never team, audit, integrations, org, guests, analytics or any reservation/property edit; payments and recorded refunds are read-only |

---


## 8. Seed (`cargo run -p superhost --bin seed`)

**Superseded by §9.6** (Ebaar Homes demo seed, EB-15). The original "Coastline Stays" seed (owner `demo@superhost.app`, password `SuperHost-Demo-2026!`) is replaced; the new seed deletes a leftover "Coastline Stays" org on its first run.

---

## 9. Ebaar Homes pivot (lane L10)

Ebaar Homes Limited runs its own short-let homes. One organization (the **storefront**) owns every property. Guests book on the website; staff run operations in the admin portal. This section adds three migrations and the rules that go with them. Nothing earlier is dropped or renamed.

### 9.1 Identity: one user table, one auth host

- Production shares the registrable domain `ebaarhomes.com` (web `ebaarhomes.com`, admin `app.ebaarhomes.com`, API `api.ebaarhomes.com`). One Better Auth configuration (`@superhost/auth`, one `BETTER_AUTH_SECRET`, issuer `https://app.ebaarhomes.com`) owns `public."user"`, `session`, `account`, `verification`, `jwks`, `rateLimit`, `trustedDevice` and `signInChallenge` (the two L14 tables below). Its HTTP handler is mounted only in `apps/admin` (`app.ebaarhomes.com/api/auth/*`); `apps/web` builds the same configuration server-side to read sessions and mint tokens (`getSession`, `getToken`) and forwards browser auth calls through a same-origin proxy route (`ebaarhomes.com/api/auth/*` → the handler). The session cookie is scoped to `.ebaarhomes.com` (`development-plan.md` §13.3). `auth migrate` runs from `apps/admin` only.
- The plugin set is email + password, `emailOTP`, `phoneNumber`, `jwt` (adds `phoneNumber`, `phoneNumberVerified` to `user`).
- A **guest** is any user. A **staff member** is a user with an `app.members` row in the storefront org. The same person can be both (same `sub`, same `app.users` row).
- Phone-only sign-up: Better Auth's `phoneNumber.signUpOnVerification` creates the user with a placeholder email `phone-<random 16 hex>@phone.ebaar.invalid` (never mailed; the notification layer skips any `@phone.ebaar.invalid` address) and name = the phone number until the guest edits it.
- `app.users` gains mirror columns (`0008`), upserted from JWT claims on every authenticated request like `email`/`name`: `email_verified`, `phone`, `phone_verified`.
- **Sign-in records (L14, `development-plan.md` §17).** `session` keeps Better Auth's `ipAddress` and `userAgent`. They are shown only to the session's own user, and a session is deleted 30 days after it expires (SEC-01's `databaseHooks.session.create.after` purge: the signing-in user's sessions expired more than 30 days ago, plus at most 200 other expired sessions per sign-in; no cron, and no IP or user agent in any log). The SEC-02 `deviceTrust` plugin adds `user.newDeviceCode boolean NOT NULL DEFAULT false`, `trustedDevice` (`id, userId, tokenHash, label, createdAt, lastUsedAt, expiresAt`, 30 days, no IP) and `signInChallenge` (`id, userId, codeHash, channel, attempts, lockedUntil, expiresAt, createdAt`). Both tables are additive `auth migrate` on `public` (FN-09). Only the auth app reads them; Rust never does (AGENTS.md §7).

### 9.2 Tenancy

- `app.organizations.is_storefront boolean NOT NULL DEFAULT false` with a unique partial index: at most one storefront. The public and guest APIs resolve the org from this flag, never from a header or the client. No storefront org → public lists are empty and booking returns `422 storefront_not_configured`.
- `POST /v1/onboarding` creates **no** org (the personal-org branch is removed); it only accepts pending invitations of the storefront org for a verified email or a verified phone (the contact the invitation names).
- Org routes accept only `X-Org-Id` = the storefront org (`api.md` §0.2); memberships of any other org (personal or the legacy "Coastline Stays" until EB-16 deletes it) grant nothing.
- Actor resolution (`X-Org-Id`) refuses an org with `is_personal = true` as if the caller were not a member (`403`). Existing personal orgs from earlier sign-ups stay in the database, unreachable. Nothing is deleted by a migration.
- Staff join only by invitation: anyone may create an account (it is a guest account); staff access exists only after an owner/manager invites an email or a Ghana phone number and the signed-in user, with that contact verified, accepts it through `POST /v1/onboarding`. An email invitation needs a verified email; a phone invitation needs a verified phone. Non-members see the admin's "No staff access" page.

### 9.3 Migration files (append-only, in this order)

| File | Contents |
|---|---|
| `0007_ebaar_enums.sql` | new enum values and types only (an added enum value cannot be used in the same transaction, so it ships alone) |
| `0008_ebaar_storefront.sql` | storefront flag, user mirror columns, property website fields, public photos, website bookings on `reservations` |
| `0009_ebaar_notifications.sql` | `provider_settings`, `notification_log` |
| `0010_invitation_phone.sql` | invitations gain a nullable `phone`, exactly one contact and per-contact pending indexes |
| `0011_contact_messages.sql` | `contact_status`, `contact_messages` |
| `0012_paystack_payments.sql` | `paystack` provider, `awaiting_payment`, payment attempts, webhook events and reservation payment columns |
| `0013_property_kind.sql` | `properties.kind`: apartment or bookable space |
| `0014_payment_attempt_mode.sql` | payment attempts carry the Paystack `test`/`live` mode they were created in |
| `0015_property_space_type.sql` | `properties.space_type`: pool, event space, garden and other bookable space kinds |
| `0016_reservation_times.sql` | reservations carry the guest's start/end times and a same-day flag |
| `0017_member_admin_role.sql` | `app.member_role` gains `admin` |
| `0018_member_support_role.sql` | `app.member_role` gains `support` (§10.2) |
| `0019_guest_engagement.sql` | guest restrictions, scheduler, reviews, chat, refunds, analytics (§10.2) |

```sql
-- 0007_ebaar_enums.sql
ALTER TYPE app.calendar_source ADD VALUE IF NOT EXISTS 'website';   -- booking request from the website
CREATE TYPE app.payment_status       AS ENUM ('not_required','pending','paid','refunded');  -- 0012 appends awaiting_payment
CREATE TYPE app.cancel_actor         AS ENUM ('guest','staff','system');
CREATE TYPE app.provider             AS ENUM ('plunk','appstract_sms');  -- 0012 appends paystack
CREATE TYPE app.provider_status      AS ENUM ('active','disabled','error');
CREATE TYPE app.notification_channel AS ENUM ('email','sms');
CREATE TYPE app.notification_status  AS ENUM ('queued','sent','failed','logged','skipped');
```

```sql
-- 0008_ebaar_storefront.sql
ALTER TABLE app.organizations ADD COLUMN is_storefront boolean NOT NULL DEFAULT false;
CREATE UNIQUE INDEX organizations_storefront_key ON app.organizations ((true)) WHERE is_storefront;

ALTER TABLE app.users
  ADD COLUMN email_verified boolean NOT NULL DEFAULT false,
  ADD COLUMN phone          text,                                   -- E.164, from the phoneNumber claim
  ADD COLUMN phone_verified boolean NOT NULL DEFAULT false;

-- Website fields. A property is on the website when published_at IS NOT NULL, archived_at IS NULL,
-- and it has exactly one listing with channel = 'direct' AND status = 'active' (its price and currency).
ALTER TABLE app.properties
  ADD COLUMN slug               text CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(slug) BETWEEN 3 AND 80),
  ADD COLUMN published_at       timestamptz,
  ADD COLUMN public_title       text NOT NULL DEFAULT '' CHECK (length(public_title) <= 120),   -- '' → falls back to name
  ADD COLUMN public_summary     text NOT NULL DEFAULT '' CHECK (length(public_summary) <= 280),
  ADD COLUMN public_description text NOT NULL DEFAULT '' CHECK (length(public_description) <= 5000),
  ADD COLUMN neighbourhood      text NOT NULL DEFAULT '' CHECK (length(neighbourhood) <= 80),    -- shown instead of the street address
  ADD COLUMN min_nights         smallint NOT NULL DEFAULT 1 CHECK (min_nights BETWEEN 1 AND 30),
  ADD COLUMN max_nights         smallint NOT NULL DEFAULT 30 CHECK (max_nights BETWEEN 1 AND 90),
  ADD CONSTRAINT properties_nights_range CHECK (min_nights <= max_nights),
  ADD CONSTRAINT properties_publish_needs_slug CHECK (published_at IS NULL OR slug IS NOT NULL);
CREATE UNIQUE INDEX properties_org_slug_key ON app.properties (org_id, slug) WHERE slug IS NOT NULL;
CREATE INDEX properties_published_idx ON app.properties (org_id) WHERE published_at IS NOT NULL AND archived_at IS NULL;

-- Public photos: an image upload on a property can be shown on the website, in `position` order.
ALTER TABLE app.uploads
  ADD COLUMN is_public boolean NOT NULL DEFAULT false,
  ADD COLUMN position  integer NOT NULL DEFAULT 0 CHECK (position >= 0),
  ADD CONSTRAINT uploads_public_images_only CHECK (NOT is_public OR (kind = 'image' AND entity_type = 'property'));
CREATE INDEX uploads_public_idx ON app.uploads (entity_id, position) WHERE is_public;

-- Website bookings are reservations with source = 'website' on the property's direct listing.
ALTER TABLE app.reservations
  ADD COLUMN guest_user_id   uuid REFERENCES app.users(id) ON DELETE SET NULL,
  ADD COLUMN booking_ref     text UNIQUE CHECK (booking_ref ~ '^EB-[0-9A-HJKMNP-TV-Z]{6}$'),  -- Crockford base32
  ADD COLUMN hold_expires_at timestamptz,
  ADD COLUMN payment_status  app.payment_status NOT NULL DEFAULT 'not_required',
  ADD COLUMN cancelled_by    app.cancel_actor,
  ADD COLUMN cancel_reason   text NOT NULL DEFAULT '' CHECK (length(cancel_reason) <= 500),
  ADD COLUMN confirmed_at    timestamptz,
  ADD COLUMN idempotency_key uuid,                                  -- guest BookingRequest.idempotencyKey (api.md §16)
  ADD CONSTRAINT reservations_website_ref CHECK (source <> 'website' OR booking_ref IS NOT NULL),
  ADD CONSTRAINT reservations_hold_only_tentative CHECK (hold_expires_at IS NULL OR status IN ('tentative','cancelled'));
CREATE UNIQUE INDEX reservations_guest_idempotency_key ON app.reservations (guest_user_id, idempotency_key)
  WHERE idempotency_key IS NOT NULL;
CREATE INDEX reservations_guest_idx ON app.reservations (guest_user_id, check_in DESC) WHERE guest_user_id IS NOT NULL;
CREATE INDEX reservations_holds_idx ON app.reservations (property_id, hold_expires_at)
  WHERE source = 'website' AND status = 'tentative';
```

```sql
-- 0009_ebaar_notifications.sql
CREATE TABLE app.provider_settings (
  id                     uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id                 uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  provider               app.provider NOT NULL,
  status                 app.provider_status NOT NULL DEFAULT 'disabled',
  config                 jsonb NOT NULL DEFAULT '{}'::jsonb,   -- non-secret: fromEmail, fromName, replyTo, senderId, Paystack mode
  secret_ciphertext      bytea,                                -- AES-256-GCM of the JSON secret map, tag appended
  secret_nonce           bytea CHECK (secret_nonce IS NULL OR length(secret_nonce) = 12),
  secret_last4           jsonb NOT NULL DEFAULT '{}'::jsonb,   -- {"apiKey":"9f2c"} or Paystack {"testApiKey":"…","liveApiKey":"…"}
  key_version            smallint NOT NULL DEFAULT 1,
  last_tested_at         timestamptz,
  last_test_error        text,                                 -- no secret, ≤ 300 chars
  updated_by             uuid REFERENCES app.users(id) ON DELETE SET NULL,
  created_at             timestamptz NOT NULL DEFAULT now(),
  updated_at             timestamptz NOT NULL DEFAULT now(),
  UNIQUE (org_id, provider),
  CHECK ((secret_ciphertext IS NULL) = (secret_nonce IS NULL)),
  CHECK (status <> 'active' OR secret_ciphertext IS NOT NULL)
);
CREATE TRIGGER provider_settings_updated_at BEFORE UPDATE ON app.provider_settings
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();

CREATE TABLE app.notification_log (
  id                   uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id               uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  channel              app.notification_channel NOT NULL,
  provider             text NOT NULL CHECK (provider IN ('plunk','appstract_sms','log')),
  template             text NOT NULL,
  recipient_masked     text NOT NULL,
  recipient_hash       text NOT NULL,          -- md5(<pepper> || ':' || lower(recipient)), pepper = INTERNAL_SERVICE_TOKEN bound as a parameter, computed in SQL; never shown
  reservation_id       uuid REFERENCES app.reservations(id) ON DELETE SET NULL,
  user_id              uuid REFERENCES app.users(id) ON DELETE SET NULL,
  status               app.notification_status NOT NULL,
  provider_message_id  text,
  error                text,
  test                 boolean NOT NULL DEFAULT false,
  created_at           timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX notification_log_org_created_idx ON app.notification_log (org_id, created_at DESC, id);
CREATE INDEX notification_log_recipient_idx   ON app.notification_log (recipient_hash, template, created_at DESC);

-- 0011_contact_messages.sql
CREATE TYPE app.contact_status AS ENUM ('new', 'read', 'closed');

CREATE TABLE app.contact_messages (
  id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id      uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  name        text NOT NULL CHECK (length(btrim(name)) BETWEEN 1 AND 120),
  email       text NOT NULL CHECK (email = lower(email) AND length(email) BETWEEN 3 AND 254),
  phone       text CHECK (phone IS NULL OR length(btrim(phone)) BETWEEN 3 AND 40),
  subject     text NOT NULL CHECK (length(btrim(subject)) BETWEEN 1 AND 120),
  message     text NOT NULL CHECK (length(btrim(message)) BETWEEN 10 AND 4000),
  status      app.contact_status NOT NULL DEFAULT 'new',
  handled_by  uuid REFERENCES app.users(id) ON DELETE SET NULL,
  created_at  timestamptz NOT NULL DEFAULT now(),
  updated_at  timestamptz NOT NULL DEFAULT now()
);
CREATE TRIGGER contact_messages_updated_at BEFORE UPDATE ON app.contact_messages
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();
CREATE INDEX contact_messages_org_created_idx ON app.contact_messages (org_id, created_at DESC, id);
CREATE INDEX contact_messages_org_status_created_idx ON app.contact_messages (org_id, status, created_at DESC, id);
CREATE INDEX contact_messages_email_recent_idx ON app.contact_messages (org_id, email, created_at DESC);

-- 0012_paystack_payments.sql
ALTER TYPE app.provider ADD VALUE IF NOT EXISTS 'paystack';
ALTER TYPE app.payment_status ADD VALUE IF NOT EXISTS 'awaiting_payment';

ALTER TABLE app.reservations
  ADD COLUMN payment_reference    text,
  ADD COLUMN payment_amount_minor bigint CHECK (payment_amount_minor IS NULL OR payment_amount_minor > 0),
  ADD COLUMN payment_currency     text CHECK (payment_currency IS NULL OR payment_currency ~ '^[A-Z]{3}$'),
  ADD COLUMN paid_at              timestamptz;

CREATE TABLE app.payment_attempts (
  id                      uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id                  uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  reservation_id          uuid NOT NULL REFERENCES app.reservations(id) ON DELETE CASCADE,
  reference               text NOT NULL UNIQUE CHECK (length(reference) BETWEEN 1 AND 100),
  amount_minor            bigint NOT NULL CHECK (amount_minor > 0),
  currency                text NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
  mode                    text NOT NULL DEFAULT 'test'
                          CHECK (mode IN ('test','live')),
  status                  text NOT NULL DEFAULT 'initialized'
                          CHECK (status IN ('initialized','paid','failed','abandoned')),
  authorization_url       text,
  access_code             text,
  provider_transaction_id bigint,
  paid_at                 timestamptz,
  created_at              timestamptz NOT NULL DEFAULT now(),
  updated_at              timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE app.provider_events (
  id                  uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  provider            app.provider NOT NULL,
  provider_event_id   text NOT NULL,
  provider_reference  text,
  payload             jsonb NOT NULL,
  status              text NOT NULL DEFAULT 'received'
                      CHECK (status IN ('received','processed','failed','ignored')),
  created_at          timestamptz NOT NULL DEFAULT now(),
  processed_at        timestamptz,
  UNIQUE (provider, provider_event_id)
);
```


Rust enum mapping as §4 (`app.provider` → `Provider { Plunk, AppstractSms }` serialised `plunk`, `appstract_sms`; `CalendarSource` gains `Website` → `website`). EB-03 adds the `Website` variant everywhere `CalendarSource` is matched, so existing code compiles and decodes website rows.

### 9.4 Booking rules (service: `features/bookings/`)

1. **Bookable** = property published (§9.3 rule) in the storefront org. The booking is written on the property's single active `direct` listing; `source = 'website'`, `status = 'tentative'`, `guest_user_id` = caller, `created_by` = caller, `guest_name/email/phone` copied from the request and the caller's verified contacts, `total_minor = nights × nightly_price_minor` of that listing, `currency` = listing currency, `booking_ref` = `EB-` + 6 Crockford base32 chars from a fresh uuid v4 (retry up to 3 times on unique violation).
2. **Hold:** `hold_expires_at = now() + 24 hours` (constant `HOLD_HOURS = 24`). A tentative website booking past its hold is **expired**: every read (public availability, quote, staff availability/timeline, dashboard) treats it as free, and `calendar_guard::lock_active_property` (the existing function every reservation/block/iCal write path calls) cancels expired holds of the locked property (`status = 'cancelled'`, `cancelled_by = 'system'`, `cancel_reason = 'hold_expired'`, `cancelled_at = now()`; expiry is judged against `clock_timestamp()`, not the transaction start, audit `reservation.expire` with actor null) **before** any overlap check, so an expired hold never blocks a new reservation, block or booking.
3. **Overlap:** unchanged (§5.3). A request over booked, blocked or held nights → `409 CALENDAR_CONFLICT` with `details.conflicts` **empty** on the guest API (no ids or labels of other stays leak).
4. **Limits:** nights within `[min_nights, max_nights]` (`422 stay_length`); `check_in` ≥ today in the property timezone and ≤ today + 365 (`422 date_out_of_range`); `guest_count ≤ max_guests` (`422 too_many_guests`); the caller has a verified email or a verified phone (`422 contact_unverified`; guests outside Ghana qualify with a verified email); at most 3 open (`tentative`, unexpired) requests per guest (`422 too_many_open_requests`); at most 10 booking creates per guest per 24 h (`429 RATE_LIMITED`).
5. **Confirm (staff O/M):** `tentative → confirmed`, sets `confirmed_at`, clears `hold_expires_at`; refused when the hold has expired (`422 hold_expired`). **Race rule (review S4):** confirm, decline and guest cancel are single conditional updates, `UPDATE app.reservations SET … WHERE id = $1 AND org_id = $2 AND source = 'website' AND status = 'tentative' AND hold_expires_at > clock_timestamp() RETURNING …` (guest cancel adds `AND guest_user_id = $3`). Zero rows → re-read the row: hold passed → `422 hold_expired` (and the next `lock_active_property` sweeps it); other status → `422 invalid_transition`; not visible → `404`. The sweep uses the mirror predicate (`hold_expires_at <= clock_timestamp()`), so exactly one of them wins at the boundary. **Decline (staff O/M):** `tentative → cancelled`, `cancelled_by = 'staff'`, `cancel_reason` required (1..500). **Guest cancel:** only `tentative` (`cancelled_by = 'guest'`); a confirmed booking → `422 contact_us_to_cancel`. Staff cancel of a website booking uses the existing cancel endpoint and sets `cancelled_by = 'staff'`.
6. Every transition writes one audit row in the same transaction: `booking.request` (actor = guest), `reservation.confirm`, `reservation.decline`, `booking.cancel` (actor = guest), `reservation.expire` (system). Notifications are sent **after** commit (`providers.md` §6).
7. A guest sees only reservations where `guest_user_id` = their `app.users.id`. Anything else is `404`.

### 9.4.1 Payment rules (service: `features/payments/`)

1. Staff confirming a website request sets `payment_status = awaiting_payment` in the same conditional update as `status = confirmed`. Manual and iCal stays keep `not_required`.
2. The guest starts Paystack from the booking page. The amount is the reservation total in minor units and the currency is the reservation currency. A same-day space stores one calendar day (`check_out = check_in + 1`, `same_day = true`) with its `start_time`/`end_time`; the guest view shows the single service date. An attempt is stored in `app.payment_attempts` in the provider's current `test` or `live` mode; a current attempt (30 minutes) of the same mode is reused, and a callback or webhook from the other mode is ignored.
3. A charge settles only when Paystack reports `success` and the amount and currency match the attempt. One conditional update sets the reservation `paid`, `payment_reference`, `payment_amount_minor`, `payment_currency` and `paid_at`; the attempt is marked `paid`. The callback and the webhook both use this update, so a second delivery changes nothing.
4. A website booking may be checked in only when `payment_status = paid` (`422 payment_required` otherwise). A failed or pending charge leaves `awaiting_payment` so the guest can try again.
5. Each Paystack webhook is claimed once in `app.provider_events` on `(provider, provider_event_id)`; the payload keeps only reference, amount, currency, status, fees and channel. No card or customer data is stored.
6. Refunds follow the published Refund and Cancellation Policy: 100% when cancelled 7 or more days before check-in, 75% at 3 to less than 7 days, 50% at 24 hours to less than 3 days, and 0% inside 24 hours or on a no-show; the policy also provides full refunds for affected accommodation and cancellations by Ebaar Homes, and no refund for ordinary early check-out. Refunds are paid back through Paystack and recorded from Paystack; the booking's `payment_status` becomes `refunded` when the full amount is returned. A guest cancels a tentative request itself; a confirmed booking goes through staff (`422 contact_us_to_cancel`), who apply this policy.

### 9.5 What is public

| Data | Public API (`/v1/public/*`) | Guest API (own bookings, `/v1/guest/*`) | Never outside staff API |
|---|---|---|---|
| Property | `slug`, `kind`, `public_title` (or `name`), `public_summary`, `public_description`, `neighbourhood`, `city`, `region`, `country_code`, bedrooms, bathrooms, half baths, `max_guests`, check-in/out times, `amenities`, `house_rules`, `min_nights`, `max_nights`, public photos (url, caption, width-agnostic), nightly price + currency of the direct listing | the same, plus `address.line1` and `postalCode` once the booking is `confirmed` or `checked_in` | `wifi_name`, `wifi_password`, `door_code`, `parking_info`, `notes`, `address_line2`, listing titles/URLs/iCal fields, other channels' prices, internal ids of listings, archived or unpublished properties |
| Calendar | per-day `available: bool` only (a day is a night for an apartment) | own bookings | other guests' names, labels, sources, reservation/block ids |
| People | nothing | own profile | other users, staff names, members |
| Contact message | write-only (`POST`), never read | — | every stored message; names, emails, phone numbers and message bodies |

A test in EB-10 and EB-11 serialises every public/guest response and asserts none of the "never" keys (camelCase) appears.

### 9.6 Seed (EB-15, `cargo run -p superhost --bin seed`; local and preview only)

Refuses to run when `APP_ENV=production` unless `--storefront-bootstrap` or `--remove-legacy-demo` is passed (§9.7). Prerequisite: `pnpm --filter @superhost/admin seed:auth` signs up all five demo users (staff and guest) through the running auth host, then marks them verified with a direct `UPDATE public."user"` (`emailVerified`, and for the guest `phoneNumber` + `phoneNumberVerified`); local/preview only, refused when `APP_ENV=production` (TS owns `public`). Password for every demo user: **`Change-Me-Demo-2026!`** (documented, demo only). Emails use the reserved `.example` TLD, so no real mailbox is ever contacted.

| Email | Phone (verified) | Role in "Ebaar Homes" |
|---|---|---|
| `owner@ebaar.example` | – | owner |
| `manager@ebaar.example` | – | manager |
| `cleaner@ebaar.example` | – | cleaner |
| `fixit@ebaar.example` | – | maintenance |
| `guest@ebaar.example` | `+233200000001` | none (guest) |

Org "Ebaar Homes" (`is_storefront = true`, `GHS`, `Africa/Accra`). Properties (all in Accra, `country_code = 'GH'`, published, each with a `direct` listing `active`):

| Property | Slug | Neighbourhood | Beds/baths/guests | Nightly (GHS) | Other listings |
|---|---|---|---|---|---|
| Osu Garden Flat | `osu-garden-flat` | Osu | 2 / 1 / 4 | 950.00 (`95000`) | airbnb |
| Labone Courtyard House | `labone-courtyard-house` | Labone | 3 / 2 + 1 half / 6 | 1 600.00 (`160000`) | booking |
| East Legon Studio | `east-legon-studio` | East Legon | 1 / 1 / 2 | 600.00 (`60000`) | – |

Plus one unpublished draft property "Cantonments Penthouse" (no slug) to prove drafts stay private. Each published property has 6–8 checklist items, public summary/description (plain, factual), amenities, house rules, `min_nights` 2/2/1. Reservations from `T-20` to `T+45` as before (one check-in today, one check-out today, one `checked_out` with a `done` turnover, two `scheduled` turnovers assigned to cleaner), plus website bookings by `guest@`: one `confirmed` (`EB-7K3Q9P`, T+10..T+13 at Osu), one `tentative` with a live hold (T+20..T+23 at Labone), one `tentative` whose hold expired yesterday (T+30..T+32 at East Legon, proves the sweep). 2 manual blocks, 4 tickets as before. No uploads (no blobs), so the website shows the photo placeholder. Provider settings are not seeded unless `SEED_PLUNK_API_KEY` / `SEED_APPSTRACT_API_KEY` are set in the shell (then `status = 'active'`, config `fromEmail = bookings@ebaarhomes.com`, `senderId = EbaarHomes`). Idempotent: deletes orgs named "Ebaar Homes" or "Coastline Stays" created by a seed user and recreates (cascade).

### 9.7 Production data (EB-16) — owner-approved 2026-11-27

Order matters: email codes need Plunk, Plunk is configured in the admin, and the admin needs an owner. The bootstrap therefore creates the org, the owner's **invitation** and (optionally) the provider rows before anyone signs up.

1. **Backup:** before step 2 (the bootstrap), create a Neon branch `pre-ebaar-<YYYYMMDD>` from production; record its id in `docs/status/L10.md`; keep it until G8. It is the rollback for every destructive step below.
2. `seed --storefront-bootstrap --owner-email <email>` (orchestrator only, `SUPERHOST_ORCHESTRATOR=1`; the email is passed at runtime and never committed): if no storefront org exists, creates "Ebaar Homes" (`is_storefront`, `GHS`, `Africa/Accra`) and a **pending `owner` invitation** for that email (`invited_by` = a system user row `app.users` with `auth_user_id = 'system:bootstrap'`, `email = 'system@ebaarhomes.invalid'`, created on first run). If `SEED_PLUNK_API_KEY` and/or `SEED_APPSTRACT_API_KEY` are set in the orchestrator's shell, it requires the production `APP_ENCRYPTION_KEY` in the same shell plus `--expect-key-check <hex from production /health>` (refuses on a missing key or a mismatch, `providers.md` §0), then encrypts them into `provider_settings` with `status = 'active'` and config `fromEmail = bookings@ebaarhomes.com`, `fromName = Ebaar Homes`, `senderId = EbaarHomes` (audit `integration.update`, actor = the system user). It never reads `public.*`, creates no properties and no demo data, and is idempotent (an existing pending invitation is kept; existing provider rows are not overwritten).
3. `seed --remove-legacy-demo` (orchestrator only): deletes the "Coastline Stays" org (cascade: properties, listings, reservations, tasks, tickets, upload rows, audit rows) after printing the blob URLs from its `app.uploads`; the orchestrator deletes those blobs with `del()`. Then, in this order: (a) the admin script `pnpm --filter @superhost/admin remove-legacy-users` (EB-15 writes it, EB-16 runs it; TS owns `public`) deletes the `session`, `account` and `user` rows of exactly `demo@superhost.app`, `cleaner@superhost.app` and `fixit@superhost.app` in one transaction (refuses any other email); (b) `seed --remove-legacy-users-mirror` deletes their `app.users` rows (memberships already went with the org); (c) the orchestrator re-runs (b) 15 minutes later, because a JWT issued before (a) stays valid for up to 15 minutes and would re-upsert an `app.users` row. Their password is published in this repository, so they must not survive on a live site.
4. The owner signs up on the website with the invited email, verifies it by email code (Plunk is live from step 2), signs in to the admin, and `POST /v1/onboarding` accepts the owner invitation. The owner then checks Integrations (both `LIVE`) and invites staff.
5. Personal orgs created by earlier sign-ups stay, unreachable (§9.2).

---

## 10. Guest engagement (lane L11, `development-plan.md` §14)

Support role, guest list and restrictions, reviews and badges, chat, scheduled jobs, refunds and abandoned payments, first-party analytics. Two migrations, both written by `GE-02` verbatim from this section; feature tasks never add a migration (a schema change found later is a request, then a new `0020+` file). §10 wins where it differs from §1–§9.

### 10.1 Principles added

1. **New tables use `text` + `CHECK` for their states, not new PostgreSQL enums**, so no later change needs an enum-only migration. The one new enum value (`member_role` `support`) ships alone in `0018`.
2. **Audit exemptions.** High-volume operational records are their own record and are **not** audited: `chat_messages`, `chat_visitors`, `chat_tickets`, `chat_escalations`, `analytics_events`, `analytics_salts`, `job_leases`, `notification_log`. Every other new write keeps AGENTS.md §2.6 (one transaction + one audit row). Retention purges (§10.9) write one summary audit row per job run per org (`retention.purge`, actor null, `changes.after` = counts), never one per deleted row.
3. **Hashes are computed in SQL** with PostgreSQL's built-in `sha256(bytea)`: `encode(sha256(convert_to($1, 'UTF8')), 'hex')` (64 lowercase hex). No hashing crate is added to `superhost`. Raw tokens (review links, chat visitor cookies, chat tickets) are never stored, logged, audited or returned after creation.
4. **Guests are people, not rows.** A guest is either a registered user (`app.users` row that is not a storefront member) or a contact found only on reservations (manual stays without an account). §10.3 fixes the identity rule; the guest list is computed by query, not stored.
5. Times shown as "today" or "this month" use the storefront org's `timezone` (`Africa/Accra`), computed in SQL: `(now() AT TIME ZONE o.timezone)::date`.

### 10.2 Migration files

| File | Contents | Task |
|---|---|---|
| `0018_member_support_role.sql` | `app.member_role` gains `support` (alone: a new enum value cannot be used in the transaction that adds it) | GE-02 |
| `0019_guest_engagement.sql` | helper functions, `guest_restrictions`, `job_leases`, `release_markers`, `review_requests`, `reviews`, chat tables + default bot answers, `payment_refunds`, payment-attempt indexes, analytics tables | GE-02 |

`backend/crates/superhost/tests/ebaar_schema.rs` asserts the applied versions; `GE-02` changes that assertion to `1..=19` and renames the test `fresh_database_applies_all_migrations`, deriving the expected count from the number of `*.sql` files in `migrations/` so later migrations do not edit it.

```sql
-- 0018_member_support_role.sql
-- Support role (data-model.md §10.8, api.md §21): runs guests' stays, reviews, messages and chat.
ALTER TYPE app.member_role ADD VALUE IF NOT EXISTS 'support' AFTER 'manager';
```

```sql
-- 0019_guest_engagement.sql
-- Guest engagement (data-model.md §10): restrictions, scheduler, reviews, chat, refunds, analytics.

-- ---- helpers -----------------------------------------------------------------------------------
-- Normalised contacts. A placeholder phone-account email is no contact at all.
CREATE FUNCTION app.normalise_email(raw text) RETURNS text
  LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$
  SELECT CASE
    WHEN raw IS NULL OR btrim(raw) = '' THEN NULL
    WHEN lower(btrim(raw)) LIKE '%@phone.ebaar.invalid' THEN NULL
    ELSE lower(btrim(raw))
  END $$;

-- E.164 from what staff or guests typed. Ghana local forms (0XXXXXXXXX, 233XXXXXXXXX) become +233….
CREATE FUNCTION app.normalise_phone(raw text) RETURNS text
  LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $$
  SELECT CASE
    WHEN d ~ '^\+[1-9][0-9]{7,14}$' THEN d
    WHEN d ~ '^00[1-9][0-9]{7,14}$' THEN '+' || substr(d, 3)
    WHEN d ~ '^0[0-9]{9}$'          THEN '+233' || substr(d, 2)
    WHEN d ~ '^233[0-9]{9}$'        THEN '+' || d
    ELSE NULL
  END
  FROM (SELECT regexp_replace(coalesce(raw, ''), '[^0-9+]', '', 'g') AS d) AS cleaned $$;

-- ---- guest restrictions (§10.3) ----------------------------------------------------------------
CREATE TABLE app.guest_restrictions (
  id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id       uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  guest_key    text NOT NULL CHECK (guest_key ~ '^(u_[0-9a-f-]{36}|e_[0-9a-f]{32}|p_[0-9a-f]{32})$'),
  user_id      uuid REFERENCES app.users(id) ON DELETE SET NULL,
  email_norm   text CHECK (email_norm IS NULL OR email_norm IS NOT DISTINCT FROM app.normalise_email(email_norm)),
  phone_norm   text CHECK (phone_norm IS NULL OR phone_norm ~ '^\+[1-9][0-9]{7,14}$'),
  kind         text NOT NULL CHECK (kind IN ('suspended', 'banned')),
  until_on     date,  -- suspended: first org-local day the guest may request again (exclusive end); banned: NULL
  reason       text NOT NULL CHECK (length(btrim(reason)) BETWEEN 3 AND 500),
  created_by   uuid NOT NULL REFERENCES app.users(id),
  created_at   timestamptz NOT NULL DEFAULT now(),
  lifted_at    timestamptz,
  lifted_by    uuid REFERENCES app.users(id),
  lift_reason  text CHECK (lift_reason IS NULL OR length(btrim(lift_reason)) BETWEEN 3 AND 500),
  CHECK ((kind = 'suspended') = (until_on IS NOT NULL)),
  CHECK (num_nonnulls(user_id, email_norm, phone_norm) >= 1),
  CHECK ((lifted_at IS NULL) = (lift_reason IS NULL)),
  CHECK (lifted_by IS NULL OR lifted_at IS NOT NULL)
);
-- At most one open (not lifted) restriction per guest. An expired suspension stays open until the
-- service closes it (lift_reason 'expired') before creating a new one.
CREATE UNIQUE INDEX guest_restrictions_one_open_key ON app.guest_restrictions (org_id, guest_key) WHERE lifted_at IS NULL;
CREATE INDEX guest_restrictions_user_idx  ON app.guest_restrictions (org_id, user_id)    WHERE lifted_at IS NULL AND user_id IS NOT NULL;
CREATE INDEX guest_restrictions_email_idx ON app.guest_restrictions (org_id, email_norm) WHERE lifted_at IS NULL AND email_norm IS NOT NULL;
CREATE INDEX guest_restrictions_phone_idx ON app.guest_restrictions (org_id, phone_norm) WHERE lifted_at IS NULL AND phone_norm IS NOT NULL;
CREATE INDEX guest_restrictions_key_idx   ON app.guest_restrictions (org_id, guest_key, created_at DESC);

-- ---- scheduler (§10.7) -------------------------------------------------------------------------
CREATE TABLE app.job_leases (
  job               text PRIMARY KEY CHECK (job ~ '^[a-z_]+\.[a-z_]+$'),
  leased_until      timestamptz,
  last_started_at   timestamptz,
  last_finished_at  timestamptz,
  last_status       text CHECK (last_status IS NULL OR last_status IN ('ok', 'partial', 'error')),
  last_processed    integer NOT NULL DEFAULT 0 CHECK (last_processed >= 0),
  last_error        text CHECK (last_error IS NULL OR length(last_error) <= 300)
);

-- Named instants. 'guest_engagement' = when this migration ran (the launch): automatic review
-- requests never go to stays that ended before it.
CREATE TABLE app.release_markers (
  name  text PRIMARY KEY CHECK (name ~ '^[a-z_]+$'),
  at    timestamptz NOT NULL DEFAULT now()
);
INSERT INTO app.release_markers (name) VALUES ('guest_engagement') ON CONFLICT (name) DO NOTHING;

-- ---- reviews (§10.4) ---------------------------------------------------------------------------
CREATE TABLE app.review_requests (
  id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id          uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  reservation_id  uuid NOT NULL REFERENCES app.reservations(id) ON DELETE CASCADE,
  kind            text NOT NULL CHECK (kind IN ('auto', 'manual')),
  token_hash      text NOT NULL UNIQUE CHECK (token_hash ~ '^[0-9a-f]{64}$'),
  requested_by    uuid REFERENCES app.users(id) ON DELETE SET NULL,   -- staff for manual; NULL for auto
  email_status    app.notification_status,                            -- NULL = not attempted
  sms_status      app.notification_status,
  expires_at      timestamptz NOT NULL,
  used_at         timestamptz,
  created_at      timestamptz NOT NULL DEFAULT now(),
  CHECK (kind = 'manual' OR requested_by IS NULL),
  CHECK (expires_at > created_at)
);
-- The automatic request is claimed by inserting it: at most one per reservation, ever.
CREATE UNIQUE INDEX review_requests_one_auto_key ON app.review_requests (reservation_id) WHERE kind = 'auto';
CREATE INDEX review_requests_reservation_idx ON app.review_requests (reservation_id, created_at DESC);

CREATE TABLE app.reviews (
  id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id          uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  reservation_id  uuid NOT NULL UNIQUE REFERENCES app.reservations(id) ON DELETE CASCADE,
  property_id     uuid NOT NULL,
  request_id      uuid NOT NULL REFERENCES app.review_requests(id) ON DELETE RESTRICT,
  guest_user_id   uuid REFERENCES app.users(id) ON DELETE SET NULL,
  display_name    text NOT NULL CHECK (length(btrim(display_name)) BETWEEN 1 AND 40),
  overall         smallint NOT NULL CHECK (overall BETWEEN 1 AND 5),
  cleanliness     smallint NOT NULL CHECK (cleanliness BETWEEN 1 AND 5),
  accuracy        smallint NOT NULL CHECK (accuracy BETWEEN 1 AND 5),
  communication   smallint NOT NULL CHECK (communication BETWEEN 1 AND 5),
  location        smallint NOT NULL CHECK (location BETWEEN 1 AND 5),
  value           smallint NOT NULL CHECK (value BETWEEN 1 AND 5),
  comment         text NOT NULL DEFAULT '' CHECK (length(comment) <= 2000),
  stay_month      date NOT NULL CHECK (extract(day FROM stay_month) = 1),  -- first day of the check-in month
  status          text NOT NULL DEFAULT 'published' CHECK (status IN ('published', 'hidden')),
  hidden_reason   text CHECK (hidden_reason IS NULL OR length(btrim(hidden_reason)) BETWEEN 3 AND 500),
  hidden_by       uuid REFERENCES app.users(id) ON DELETE SET NULL,
  hidden_at       timestamptz,
  submitted_at    timestamptz NOT NULL DEFAULT now(),
  updated_at      timestamptz NOT NULL DEFAULT now(),
  FOREIGN KEY (property_id, org_id) REFERENCES app.properties(id, org_id) ON DELETE CASCADE,
  CHECK ((status = 'hidden') = (hidden_at IS NOT NULL)),
  CHECK ((status = 'hidden') = (hidden_reason IS NOT NULL))
);
CREATE TRIGGER reviews_updated_at BEFORE UPDATE ON app.reviews
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();
CREATE INDEX reviews_property_published_idx ON app.reviews (property_id, submitted_at DESC, id) WHERE status = 'published';
CREATE INDEX reviews_org_submitted_idx      ON app.reviews (org_id, submitted_at DESC, id);
CREATE INDEX reviews_guest_idx              ON app.reviews (guest_user_id) WHERE guest_user_id IS NOT NULL;

-- ---- chat (§10.5) ------------------------------------------------------------------------------
-- A browser, not a person: the guest a conversation belongs to is chat_conversations.guest_user_id.
CREATE TABLE app.chat_visitors (
  id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id         uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  token_hash     text NOT NULL UNIQUE CHECK (token_hash ~ '^[0-9a-f]{64}$'),  -- sha256 of the eb_chat cookie
  created_at     timestamptz NOT NULL DEFAULT now(),
  last_seen_at   timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE app.chat_conversations (
  id                    uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id                uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  visitor_id            uuid NOT NULL REFERENCES app.chat_visitors(id) ON DELETE CASCADE,
  guest_user_id         uuid REFERENCES app.users(id) ON DELETE CASCADE,  -- set once (§10.5.1), never changed to another user
  client_hash           text CHECK (client_hash IS NULL OR client_hash ~ '^[0-9a-f]{32}$'),  -- X-Chat-Client (§10.5.12); cleared after 2 days
  status                text NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'closed')),
  contact_name          text CHECK (contact_name IS NULL OR length(btrim(contact_name)) BETWEEN 1 AND 120),
  contact_email         text CHECK (contact_email IS NULL OR (contact_email = lower(contact_email) AND length(contact_email) BETWEEN 3 AND 254)),
  contact_phone         text CHECK (contact_phone IS NULL OR contact_phone ~ '^\+[1-9][0-9]{7,14}$'),
  handoff_at            timestamptz,          -- first time the visitor asked for a person or wrote free text
  awaiting_since        timestamptz,          -- oldest visitor message not answered by staff; NULL = nothing waiting
  escalated_for         timestamptz,          -- the awaiting_since value the last staff digest covered
  ack_for               timestamptz,          -- the awaiting_since value the automatic acknowledgement covered
  last_seq              integer NOT NULL DEFAULT 0 CHECK (last_seq >= 0),
  visitor_read_seq      integer NOT NULL DEFAULT 0 CHECK (visitor_read_seq >= 0),
  visitor_notified_seq  integer NOT NULL DEFAULT 0 CHECK (visitor_notified_seq >= 0),
  visitor_notified_at   timestamptz,
  first_page            text CHECK (first_page IS NULL OR length(first_page) <= 120),
  first_staff_reply_at  timestamptz,
  last_message_at       timestamptz NOT NULL DEFAULT now(),
  closed_at             timestamptz,
  closed_by             uuid REFERENCES app.users(id) ON DELETE SET NULL,
  created_at            timestamptz NOT NULL DEFAULT now(),
  updated_at            timestamptz NOT NULL DEFAULT now(),
  CHECK ((status = 'closed') = (closed_at IS NOT NULL)),
  CHECK (awaiting_since IS NULL OR status = 'open')
);
CREATE TRIGGER chat_conversations_updated_at BEFORE UPDATE ON app.chat_conversations
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();
-- One open conversation per browser and person: an anonymous one (guest_user_id NULL) and one per signed-in
-- guest may be open on the same browser at once (§10.5.1).
CREATE UNIQUE INDEX chat_conversations_one_open_key ON app.chat_conversations
  (visitor_id, coalesce(guest_user_id, '00000000-0000-0000-0000-000000000000'::uuid)) WHERE status = 'open';
CREATE INDEX chat_conversations_client_idx    ON app.chat_conversations (org_id, client_hash, created_at) WHERE client_hash IS NOT NULL;
CREATE INDEX chat_conversations_org_last_idx  ON app.chat_conversations (org_id, last_message_at DESC, id);
CREATE INDEX chat_conversations_awaiting_idx  ON app.chat_conversations (org_id, awaiting_since) WHERE awaiting_since IS NOT NULL;
CREATE INDEX chat_conversations_guest_idx     ON app.chat_conversations (guest_user_id) WHERE guest_user_id IS NOT NULL;

CREATE TABLE app.chat_messages (
  id               bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  org_id           uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  conversation_id  uuid NOT NULL REFERENCES app.chat_conversations(id) ON DELETE CASCADE,
  seq              integer NOT NULL CHECK (seq >= 1),
  author_kind      text NOT NULL CHECK (author_kind IN ('visitor', 'bot', 'staff', 'system')),
  author_user_id   uuid REFERENCES app.users(id) ON DELETE SET NULL,
  body             text NOT NULL CHECK (length(btrim(body)) BETWEEN 1 AND 2000),
  bot_answer_id    uuid,                -- the answer a bot message repeated (no FK: answers may be deleted)
  client_id        uuid,                -- sender's idempotency key
  created_at       timestamptz NOT NULL DEFAULT now(),
  UNIQUE (conversation_id, seq),
  CHECK (author_kind = 'staff' OR author_user_id IS NULL)
);
CREATE UNIQUE INDEX chat_messages_client_key ON app.chat_messages (conversation_id, client_id) WHERE client_id IS NOT NULL;
CREATE INDEX chat_messages_org_created_idx ON app.chat_messages (org_id, created_at);

CREATE TABLE app.chat_bot_answers (
  id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id      uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  question    text NOT NULL CHECK (length(btrim(question)) BETWEEN 1 AND 120),
  answer      text NOT NULL CHECK (length(btrim(answer)) BETWEEN 1 AND 1000),
  position    integer NOT NULL DEFAULT 0 CHECK (position >= 0),
  active      boolean NOT NULL DEFAULT true,
  updated_by  uuid REFERENCES app.users(id) ON DELETE SET NULL,
  created_at  timestamptz NOT NULL DEFAULT now(),
  updated_at  timestamptz NOT NULL DEFAULT now()
);
CREATE TRIGGER chat_bot_answers_updated_at BEFORE UPDATE ON app.chat_bot_answers
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();
CREATE INDEX chat_bot_answers_org_idx ON app.chat_bot_answers (org_id, position, id);

CREATE TABLE app.chat_canned_replies (
  id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id      uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  title       text NOT NULL CHECK (length(btrim(title)) BETWEEN 1 AND 80),
  body        text NOT NULL CHECK (length(btrim(body)) BETWEEN 1 AND 2000),
  position    integer NOT NULL DEFAULT 0 CHECK (position >= 0),
  updated_by  uuid REFERENCES app.users(id) ON DELETE SET NULL,
  created_at  timestamptz NOT NULL DEFAULT now(),
  updated_at  timestamptz NOT NULL DEFAULT now()
);
CREATE TRIGGER chat_canned_replies_updated_at BEFORE UPDATE ON app.chat_canned_replies
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();
CREATE INDEX chat_canned_replies_org_idx ON app.chat_canned_replies (org_id, position, id);

-- One-time WebSocket tickets (api.md §24): 60 s, single use, hash only.
CREATE TABLE app.chat_tickets (
  token_hash  text PRIMARY KEY CHECK (token_hash ~ '^[0-9a-f]{64}$'),
  org_id      uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  kind        text NOT NULL CHECK (kind IN ('visitor', 'staff')),
  visitor_id  uuid REFERENCES app.chat_visitors(id) ON DELETE CASCADE,
  guest_user_id uuid REFERENCES app.users(id) ON DELETE CASCADE,  -- visitor ticket issued with a guest JWT (§10.5.13)
  user_id     uuid REFERENCES app.users(id) ON DELETE CASCADE,
  expires_at  timestamptz NOT NULL,
  used_at     timestamptz,
  created_at  timestamptz NOT NULL DEFAULT now(),
  CHECK ((kind = 'visitor') = (visitor_id IS NOT NULL)),
  CHECK ((kind = 'staff') = (user_id IS NOT NULL)),
  CHECK (guest_user_id IS NULL OR kind = 'visitor')
);
CREATE INDEX chat_tickets_expiry_idx ON app.chat_tickets (expires_at);

CREATE TABLE app.chat_escalations (
  id                  uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id              uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  conversation_count  integer NOT NULL CHECK (conversation_count > 0),
  sms_sent            boolean NOT NULL DEFAULT false,  -- the digest included the SMS part (daily cap, §10.5.10)
  email_recipients    integer NOT NULL DEFAULT 0 CHECK (email_recipients >= 0),
  sms_recipients      integer NOT NULL DEFAULT 0 CHECK (sms_recipients >= 0),
  created_at          timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX chat_escalations_org_created_idx ON app.chat_escalations (org_id, created_at DESC);

-- Default bot answers for the storefront org that already exists in production (§10.5.3).
-- Local and preview databases get them from the seed (GE-23).
INSERT INTO app.chat_bot_answers (org_id, question, answer, position)
SELECT o.id, v.question, v.answer, v.position
  FROM app.organizations o
 CROSS JOIN (VALUES
   (0, 'How do I book?', 'Choose an apartment or space, pick your dates and send a request. We reply within 24 hours. Once we confirm, you pay securely online from your booking page.'),
   (1, 'How do I pay?', 'After we confirm your request, you pay by card or mobile money through Paystack from your booking page. We do not take payment before we confirm.'),
   (2, 'What are check-in and check-out times?', 'Each home shows its check-in and check-out times on its page. You choose your arrival and departure times within those hours when you send a request.'),
   (3, 'Can I cancel?', 'You can cancel a request from your booking page until we confirm it. For a confirmed booking, read our refund policy or ask us here.'),
   (4, 'Can you arrange airport pickup or other services?', 'We can arrange some services on request, subject to availability. See Guest experiences and services, or ask us here.'),
   (5, 'Do you take corporate or long stays?', 'Tell us your dates, the number of guests and what you need on the Corporate and extended stays page, or ask us here, and we will check what we can offer.')
 ) AS v(position, question, answer)
 WHERE o.is_storefront
   AND NOT EXISTS (SELECT 1 FROM app.chat_bot_answers b WHERE b.org_id = o.id);

-- ---- refunds and payment attempts (§10.6) ------------------------------------------------------
-- Refunds are issued in the Paystack dashboard; this table only records what Paystack reports.
CREATE TABLE app.payment_refunds (
  id                  uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id              uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  reservation_id      uuid NOT NULL REFERENCES app.reservations(id) ON DELETE CASCADE,
  attempt_id          uuid NOT NULL REFERENCES app.payment_attempts(id) ON DELETE CASCADE,  -- the paid attempt it refunds
  provider_refund_id  bigint NOT NULL UNIQUE,                  -- Paystack refund id
  amount_minor        bigint NOT NULL CHECK (amount_minor > 0),
  currency            text NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
  status              text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'processed', 'failed')),
  processed_at        timestamptz,                             -- when this system first saw it processed
  last_checked_at     timestamptz,
  created_at          timestamptz NOT NULL DEFAULT now(),
  updated_at          timestamptz NOT NULL DEFAULT now(),
  CHECK ((status = 'processed') = (processed_at IS NOT NULL))
);
CREATE TRIGGER payment_refunds_updated_at BEFORE UPDATE ON app.payment_refunds
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();
CREATE INDEX payment_refunds_reservation_idx ON app.payment_refunds (reservation_id, created_at);
CREATE INDEX payment_refunds_org_created_idx ON app.payment_refunds (org_id, created_at);
CREATE INDEX payment_refunds_pending_idx     ON app.payment_refunds (created_at) WHERE status = 'pending';
CREATE INDEX payment_attempts_org_created_idx ON app.payment_attempts (org_id, created_at);
CREATE INDEX payment_attempts_initialized_idx ON app.payment_attempts (created_at) WHERE status = 'initialized';

-- ---- analytics (§10.9) -------------------------------------------------------------------------
-- One random salt per storefront-local day (analytics is storefront only, so no org column); deleted after
-- two days, so a visitor hash cannot be recomputed.
CREATE TABLE app.analytics_salts (
  day         date PRIMARY KEY,
  salt        bytea NOT NULL CHECK (length(salt) = 32),
  created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE app.analytics_events (
  id             bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  org_id         uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  occurred_at    timestamptz NOT NULL DEFAULT now(),
  day            date NOT NULL,                     -- org-local calendar day
  path           text NOT NULL CHECK (path ~ '^/[a-z0-9/-]*$' AND length(path) BETWEEN 1 AND 120),  -- normalised (§10.9)
  property_id    uuid REFERENCES app.properties(id) ON DELETE SET NULL,
  referrer_host  text CHECK (referrer_host IS NULL OR referrer_host ~ '^[a-z0-9.-]{1,253}$'),
  country_code   char(2) CHECK (country_code IS NULL OR country_code ~ '^[A-Z]{2}$'),
  device         text NOT NULL CHECK (device IN ('mobile', 'tablet', 'desktop')),
  visitor_hash   text NOT NULL CHECK (visitor_hash ~ '^[0-9a-f]{32}$')
);
CREATE INDEX analytics_events_org_day_idx      ON app.analytics_events (org_id, day);
CREATE INDEX analytics_events_property_day_idx ON app.analytics_events (property_id, day) WHERE property_id IS NOT NULL;
CREATE INDEX analytics_events_visitor_idx      ON app.analytics_events (visitor_hash, occurred_at);
```

### 10.3 Guest identity, stats and restrictions (service: `features/guests/`)

**Staff are not guests.** A user with an `app.members` row in the storefront org is never listed and can never be restricted (`422 staff_member`). A contact (email or phone) equal to a storefront member's email or phone is also refused (`422 staff_member`).

**Guest key** (stable, opaque to clients, used in URLs):

| Key | Who | Reservations that belong to it |
|---|---|---|
| `u_<users.id>` | a registered user who is not staff | `guest_user_id = U`, plus reservations with `guest_user_id IS NULL` whose `app.normalise_email(guest_email)` equals U's email **and** U's email is verified, or whose `app.normalise_phone(guest_phone)` equals U's phone **and** U's phone is verified |
| `e_<md5(email_norm)>` | an unregistered contact with an email | `guest_user_id IS NULL`, not claimed by a `u_` key, `normalise_email(guest_email) = email_norm` |
| `p_<md5(phone_norm)>` | an unregistered contact with only a phone | `guest_user_id IS NULL`, not claimed, `normalise_email(guest_email) IS NULL`, `normalise_phone(guest_phone) = phone_norm` |

Reservations with neither a usable email nor phone (typically iCal "Airbnb guest" rows) belong to no guest and are not listed. Only reservations of the storefront org count. Registered guests with no reservation are listed (signed up, never booked). The list is computed with one CTE per request (no stored guest table); it is designed for the storefront's scale (≤ 50 000 reservations) and paged with the §0.4 cursor over `(last_seen_at DESC, key)`.

**Stats** (per guest; "stay" = reservation with `status <> 'cancelled'`; money per currency; "today" org-local):

| Field | Rule |
|---|---|
| `bookings` | reservations of any status except cancelled holds that expired (`cancel_reason = 'hold_expired'`) |
| `completedStays` | `status = 'checked_out'` |
| `nights` | sum of `check_out - check_in` over completed stays |
| `upcoming` | `status IN ('tentative','confirmed')` with `check_in >= today` (tentative only while the hold is live) |
| `cancellations` | `{ byGuest, byStaff, expired }` from `cancelled_by` / `cancel_reason = 'hold_expired'` (manual cancels with `cancelled_by IS NULL` count as `byStaff`) |
| `paidSpend` | `[{ currency, amountMinor }]` = sum of `payment_amount_minor` where `payment_status IN ('paid','refunded')` minus processed refunds (§10.6) |
| `refunded` | `[{ currency, amountMinor }]` processed refunds |
| `ratingsGiven` | `{ count, average }` over the guest's reviews (any status), average to one decimal or `null` |
| `favouriteProperty` | the property with most completed stays (ties → most recent stay), `{ id, name, stays }` or `null` |
| `firstSeenAt` / `lastSeenAt` | min / max of the user's `created_at`, `updated_at` (registered) and the reservations' `created_at` |
| `lastStayOn` | max `check_out` of completed stays or `null` |

**Likelihood to book again** — a transparent estimate, never a promise; a pure function in `features/guests/likelihood.rs`, unit-tested on every rule:

| Rule (evaluated in order, all that apply) | Points | Reason code |
|---|---:|---|
| base | +20 | `base` |
| ≥ 1 completed stay | +25 | `stayed_before` |
| ≥ 2 completed stays | +15 | `returning_guest` |
| ≥ 3 completed stays | +10 | `regular_guest` |
| last completed stay within 180 days | +10 | `recent_stay` |
| an upcoming booking | +15 | `has_upcoming` |
| average rating given ≥ 4.0 (≥ 1 review) | +10 | `rated_highly` |
| average rating given ≤ 2.0 (≥ 1 review) | −15 | `rated_poorly` |
| ≥ 2 cancellations by the guest | −20 | `cancels_often` |
| no completed stay and ≥ 1 expired or declined request | −10 | `never_stayed` |

Score = clamp(sum, 0, 100). Level: `high` ≥ 65, `medium` 35–64, `low` < 35. An **active** restriction forces score 0, level `low`, single reason `restricted`. Each reason is returned as `{ code, points, text }` with the English text fixed in `api.md` §22.3. The UI labels the block "Estimate".

**Restrictions:**

- **A guest's restriction set** (rows belong to a person, not to the key they were created under, so a ban made on a contact stays visible and liftable after that person registers):
  - `u_` key: rows of the storefront where `user_id` = U, **or** `email_norm` = `normalise_email(U's email)` and U's email is verified, **or** `phone_norm` = `normalise_phone(U's phone)` and U's phone is verified.
  - `e_` key: rows where `email_norm` = the key's email. `p_` key: rows where `phone_norm` = the key's phone.
  - Every guest-facing-to-staff use reads this set, never `guest_key` alone: the summary's `restriction`, the detail's `restrictions`, the `status` filter, the likelihood override, the lift route (an id outside the set → `404`) and the refusal of a second active restriction (`409`).
  - When the set holds more than one active row, the summary shows the strongest: a ban over a suspension, then the latest `until_on`, then the newest. Lifting one leaves the others active.
- Kinds: `suspended` (until `until_on`, exclusive, org-local; 1..730 days ahead) and `banned` (no end). Reason 3..500 chars, required; lifting requires its own reason. Both audited (`guest.restrict`, `guest.lift`, entity `guest_restriction`).
- **What a restriction stores** (only contacts the guest has proved or that identify them, so a ban never spills onto someone whose address was typed by another person):
  - registered guest (`u_` key): `user_id`; `email_norm` = `normalise_email(users.email)` **only when** `users.email_verified`; `phone_norm` = `normalise_phone(users.phone)` **only when** `users.phone_verified`. Unverified contacts and contacts found only on reservations are not stored.
  - contact guest (`e_` key): `email_norm` = the email that defines the key, nothing else.
  - contact guest (`p_` key): `phone_norm` = the phone that defines the key, nothing else.
  Every open but expired suspension in the guest's restriction set is closed first (`lift_reason = 'expired'`, `lifted_by` = caller) in the same transaction.
- **Active** = `lifted_at IS NULL AND (kind = 'banned' OR until_on > today)`.
- **Matching at booking and payment time (evasion rule):** the caller is restricted when any active row of the storefront matches `user_id` = caller, **or** `email_norm` = `normalise_email(caller's email)` (verified or not, placeholder excluded), **or** `phone_norm` = `normalise_phone(caller's phone)` (verified or not), **or** `phone_norm` = `normalise_phone(request.contactPhone)`. The stored side is always a proved or identifying contact, so the caller side may be unverified: a new account typing the banned guest's verified email or phone, or a contact guest's own email or phone, is blocked; a person whose address someone else once typed unverified is not.
- **Matching for staff views** (`guestRestriction` on reservations, dashboard and chat): the same active rows matched against the reservation's `guest_user_id`, `normalise_email(guest_email)`, `normalise_phone(guest_phone)` (or the conversation's `guest_user_id`, `contact_email`, `contact_phone`). Shown to staff only, never acted on automatically.
- **Effects:**

| Action | Suspended | Banned |
|---|---|---|
| `POST /v1/guest/bookings` | `422 guest_restricted` | `422 guest_restricted` |
| `POST /v1/guest/bookings/{ref}/pay` (existing confirmed booking) | allowed | `422 guest_restricted` |
| guest cancel of own request, viewing own bookings, account | allowed | allowed |
| website chat | allowed (staff see the pill) | allowed (staff see the pill) |
| review link already received | allowed | allowed |
| sign-up / sign-in (Better Auth) | not blocked (the API decides; the guest sees the neutral message only when they act) | same |
| staff creating a manual reservation for the guest | allowed; the reservation shows the pill | allowed; the reservation shows the pill |

  The guest-facing message is always the same neutral sentence (`api.md` §22.4) with no kind, reason or date. Existing bookings are **never** cancelled automatically; every staff reservation view of a matching reservation carries `guestRestriction: "suspended" | "banned" | null`.

### 10.4 Reviews (service: `features/reviews/`)

1. **One review per reservation** (`reviews.reservation_id UNIQUE`). A review exists only through a valid request token.
2. **Eligible reservation:** storefront org, `status IN ('checked_in','checked_out')`. Staff may request during the stay (`checked_in`) or after (`checked_out`).
3. **Recipients:** email = `normalise_email` of the linked user's verified email for website bookings, else of `guest_email`; SMS = `normalise_phone` of the linked user's verified phone, else of `guest_phone`, sent **only** when it starts with `+233` (`providers.md` §4). No usable contact → `422 no_contact` (manual) / skipped (auto).
4. **Token:** the 32 bytes of two uuid v4 (`getrandom`; 244 random bits, the version and variant bits are fixed), base64url without padding (43 chars); the token travels only in the emailed web path and in API request bodies (`api.md` §25.2), never in an API path or query; stored as `sha256` hex (§10.1.3). Expires 30 days after creation (`REVIEW_LINK_DAYS = 30`). Several requests may exist for one reservation; the first submit consumes its token (`used_at`) and creates the review; every other token of that reservation then answers `already_reviewed`.
5. **Manual requests** (staff): rate 3 per reservation per 24 h (`429`); refused when a review exists (`422 already_reviewed`).
6. **Automatic request** (job `reviews.auto_requests`, §10.7): one per reservation ever (unique index), only for `source IN ('manual','website')` (channel guests review on the channel), never for cancelled reservations or no-shows, never when a review exists. **Due instant:**
   - `status = 'checked_out'`: `checked_out_at + 2 hours`;
   - `status = 'checked_in'` (staff have not checked the guest out): the scheduled checkout instant + 2 hours, where the scheduled checkout = `(check_out + coalesce(end_time, property.check_out_time)) AT TIME ZONE property.timezone` (for `same_day` spaces, `check_in + coalesce(end_time, property.check_out_time)`);
   - `status = 'confirmed'` and never checked in = a possible no-show: **never**.
   The job selects reservations whose due instant is in `[max(release_markers.guest_engagement, now() − 7 days), now()]`, so nothing is sent for stays that ended before launch, and a job outage longer than 7 days skips rather than floods. Claim = `INSERT … kind = 'auto' … ON CONFLICT DO NOTHING RETURNING id`; only an inserted row is sent; the send result is written to `email_status`/`sms_status`. At most once: a crash after the insert means that reservation gets no automatic request (staff can still request manually).
7. **Submit:** `overall`, five categories (`cleanliness`, `accuracy`, `communication`, `location`, `value`), each 1..5; `comment` 0..2000 (trimmed); `displayName` 1..40, no `@`, no `://`, default = first word of `guest_name`. `stay_month` = first day of the check-in month. `guest_user_id` = the reservation's `guest_user_id`. Published immediately. Consume and insert in one transaction: `UPDATE app.review_requests SET used_at = now() WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now() RETURNING …`; zero rows → re-read: used → `422 review_link_used`, expired → `422 review_link_expired`, unknown → `404`. A unique violation on `reviews.reservation_id` → `422 already_reviewed`. Audit `review.submit` (actor = `guest_user_id` or null).
8. **Moderation:** owner, admin, manager or support may hide (reason 3..500) and unhide. Audited `review.hide` / `review.unhide`. Hidden reviews are excluded from public lists, averages and badges; staff still see them.
9. **Ratings and badges** (computed on read in `features/reviews/badges.rs`, pure and unit-tested; public responses cache 60 s):
   - Per property over **published** reviews: `count` = v, `average` R = mean of `overall` (one decimal in responses; full precision for ranking), category averages likewise.
   - Per kind (`apartment`, `space` separately) over published properties: C = mean `overall` of all published reviews of that kind; prior weight m = 3.
   - Score = `(v / (v + m)) × R + (m / (v + m)) × C`.
   - Eligible for a badge: v ≥ 3 **and** R ≥ 4.0 **and** the property is published.
   - Rank eligible properties of each kind by score desc, then v desc, then slug asc. Rank 1 → `guest_choice` ("Guest choice"), 2 → `second_favourite` ("2nd guest favourite"), 3 → `third_favourite` ("3rd guest favourite"); others → `null`.
   - `rating` is `null` when v = 0.

### 10.5 Chat (service: `features/chat/`)

1. **Visitor identity:** the web app sets an httpOnly cookie `eb_chat` (the 32 bytes of two uuid v4, base64url, 43 chars; `Secure` outside development, `SameSite=Lax`, `Path=/`, `Max-Age` 30 days) **only when the visitor opens the chat**, and forwards it to the API in `X-Chat-Visitor`. The API stores `sha256` of it in `chat_visitors.token_hash` (upsert on first use; `last_seen_at` updated at most once a minute). A `chat_visitors` row is a **browser**, not a person. When the visitor is signed in, the web also sends the guest JWT; the person a conversation belongs to is `chat_conversations.guest_user_id`:
   - **Current conversation** of a request = the browser's open conversation whose `guest_user_id` equals the JWT user, or, without a JWT, the browser's open conversation with `guest_user_id IS NULL`.
   - **Linking:** a signed-in request that has no current conversation but finds the browser's open anonymous conversation sets its `guest_user_id` to the JWT user (conditional update `WHERE guest_user_id IS NULL`) and uses it. A non-null `guest_user_id` is **never** changed to another user.
   - A conversation with `guest_user_id` set is shown, written to and pushed (socket) **only** for requests and tickets that carry that user's JWT. Any other request on the same browser (signed out, or another guest) gets a fresh state (`conversation: null`); its next message starts a new conversation.
   - Signing out on the website clears the `eb_chat` cookie (GE-16), so the next visitor on a shared browser starts as a new browser.
   The cookie never grants anything beyond the current conversation.
2. **Conversation:** at most one `open` conversation per browser and person (`chat_conversations_one_open_key`: the anonymous one and one per signed-in guest). It is created on the first visitor action (quick question, free text or contact form). `first_page` = the normalised page path (§10.9) where it started.
3. **Bot:** no LLM. Greeting (fixed text, `api.md` §23.4) + the org's active `chat_bot_answers` ordered by `position` as quick-question chips. Choosing one appends a `visitor` message with the question text and a `bot` message with the answer (`bot_answer_id` set); this does **not** set `awaiting_since`. Staff edit answers (owner, admin, manager, support); 0..20 active answers.
4. **Talk to a person:** a fixed button. The visitor gives a name (1..120) and an email or a phone (at least one; phone normalised to E.164 by `normalise_phone`, any country, texted only by the follow-up of rule 11, and only when it is a Ghana mobile). Signed-in visitors skip the form (their verified contacts are used). The form writes a `system` message "<name> asked to talk to a person." and sets `handoff_at`, `awaiting_since` (if null).
   **Offline prompt:** when `staffOnline` (rule 14) is false, an anonymous visitor whose conversation has no contact is shown the same form before their first free-text message is sent (the web holds the message; the visitor may send without details). No API change beyond rule 14.
5. **Free text** from the visitor sets `handoff_at` (if null) and `awaiting_since` (if null). **One automatic acknowledgement per waiting episode:** when `awaiting_since` is newly set and `ack_for IS DISTINCT FROM awaiting_since`, the service appends one `bot` message (text `api.md` §23.4, with or without the "leave a contact" sentence) and sets `ack_for = awaiting_since`.
6. **Staff reply** (owner, admin, manager, support): appends a `staff` message, clears `awaiting_since`, sets `first_staff_reply_at` if null. Canned replies only prefill the composer; they are sent as normal staff messages.
7. **Close / reopen:** staff close (`closed_at`, `closed_by`, `awaiting_since = NULL`); audited `chat.close`. A visitor message after closing starts a **new** conversation. Reopen (staff, only if the same browser and person — `visitor_id` and `guest_user_id` — has no other open conversation, else `409 CONFLICT`) audited `chat.reopen`.
8. **Sequence:** every message takes `seq = last_seq + 1` under `SELECT … FOR UPDATE` of the conversation row, in the same transaction that updates `last_seq`, `last_message_at` and the waiting fields, then `SELECT pg_notify('chat_events', <payload>)` (`api.md` §24.4). The notification is delivered on commit.
9. **Idempotency:** `client_id` (uuid from the sender) is unique per conversation; a repeat returns the existing message with `200`.
10. **Escalation** (job `chat.escalate`, §10.7) — **at most one staff digest per org per hour, and SMS in at most 12 digests per org per 24 hours**. Per storefront org, in one transaction under `pg_advisory_xact_lock(hashtext('chat.escalate:' || org_id))`:
    1. **Hourly gate:** if a `chat_escalations` row of the org has `created_at > now() − 60 minutes`, stop (nothing is claimed; waiting conversations stay unclaimed and are picked up by the first run after the hour).
    2. **Claim:** conversations with `awaiting_since <= now() − 60 minutes` and `escalated_for IS DISTINCT FROM awaiting_since` are claimed with `UPDATE … SET escalated_for = awaiting_since … RETURNING` (`FOR UPDATE SKIP LOCKED` in the selecting CTE). Zero rows → stop. A conversation is therefore marked notified **only** by the digest that includes it; one that waited through the hourly gate is included in the next digest.
    3. **SMS cap:** `sms_sent` = (count of the org's `chat_escalations` rows with `sms_sent` and `created_at > now() − 24 hours`) < 12.
    4. Insert one `chat_escalations` row (`conversation_count` = all conversations currently waiting ≥ 60 minutes, claimed now or earlier; `sms_sent`), commit.
    After commit the digest goes to every storefront member with role `owner`, `admin`, `manager` or `support` (`notifications::repo::staff_recipients_with_phone`): email to the user's verified real email; SMS to the user's verified phone when it is `+233` **and** `sms_sent` is true. When the cap withholds the SMS, the job logs one `error`-level line (`chat escalation SMS daily cap reached`, org id only) for that digest. The row's `email_recipients`/`sms_recipients` are then updated with the counts sent. The digest names no visitor and contains no message text. A new waiting episode (staff replied, visitor wrote again) can be escalated again. Worst case per staff member: 24 digest emails and 12 digest SMS per day.
11. **Visitor follow-up** (job `chat.visitor_followup`): when the newest `staff` message has `seq > visitor_read_seq` and `seq > visitor_notified_seq`, is older than **30 minutes**, **no `visitor` message has a higher `seq`**, the conversation has a reachable contact, and `visitor_notified_at` is null or older than 6 hours, the episode is claimed first by the conditional update of `visitor_notified_seq`/`visitor_notified_at`, committed before any send and never retried. Then:
    - **email** `chat_reply_visitor` is sent when an address is reachable: `contact_email`, else the linked user's verified real email (quotes as before);
    - **SMS** `chat_reply_visitor_sms` is sent when a Ghana mobile is reachable: `contact_phone`, else the linked user's verified phone, **only** when it matches `^\+233[25]\d{8}$`; a number that is not a Ghana mobile, or a send over the caps of `providers.md` §8.3, is logged `skipped`.
    Both are sent when both are reachable; each channel is sent at most once per episode, and an email failure does not stop the SMS. A conversation with neither an email nor a phone is not claimed.
12. **Limits:** visitor messages 10 per minute and 60 per hour per browser (`429`); new conversations **10 per hour per client** (`chat_conversations.client_hash` = the `X-Chat-Client` header, `api.md` §21.2: a salted hash of the client IP computed by the web server; the raw IP never reaches the API and the hash is never logged) **and** 120 per hour across the storefront (`429` with the §23.4 busy message; the widget shows the contact page link); contact forms 5 per hour per browser; staff messages 30 per minute per user. `chat.purge` sets `client_hash = NULL` on conversations created more than 2 days ago.
13. **Visibility:** a visitor sees only their current conversation (rule 1) and its messages, plus a conversation closed less than 24 hours ago that belonged to the same browser **and** person (same `visitor_id`, same `guest_user_id` rule as rule 1; so a reply right before closing is still readable). A visitor ticket records the JWT user (`chat_tickets.guest_user_id`) and its socket delivers only what that rule shows. Staff of the storefront with chat roles see all conversations. Staff names shown to visitors are the staff user's **first name** only. A visitor read (`api.md` §23.2, `POST /v1/chat/visitor/read`) sets `visitor_read_seq` = max(current, min(seq, last_seq)) on the conversation this rule shows.
14. **Staff online** (`staffOnline`, a boolean, never names or counts): true when the storefront has a `staff` `chat_tickets` row created in the last 5 minutes whose `user_id` is still a member with role owner, admin, manager or support, or a `staff` message created in the last 10 minutes. Computed per request in `features/chat/repo.rs`; no table.

### 10.6 Refunds recorded from Paystack, and abandoned payments (service: `features/payments/`)

**Refunds are issued in the Paystack dashboard**, never from the admin or the API: there is no route that creates a refund and nothing calls Paystack's create-refund endpoint (the existing `PaystackClient::refund` stays unused). L11 only **records** refunds Paystack reports, shows them read-only on the reservation and counts them in analytics.

1. **Abandoned:** job `payments.abandon` sets `status = 'abandoned'` on attempts `status = 'initialized'` older than 60 minutes (one statement, `RETURNING id`; audit one `payment_attempt.abandon` row per run with the count, actor null). The connector's `TransactionStatus` gains `Abandoned` (Paystack `abandoned`), and a verify that reports it marks the attempt `abandoned` instead of `failed`. A late success (webhook or callback) still settles an abandoned attempt (`settle` already matches `status <> 'paid'`).
2. **Which refund belongs to which payment:** a Paystack refund is recorded only against a **paid** `payment_attempts` row of the storefront (same Paystack mode) and only when Paystack's own answer ties it to that attempt: the refund's `transaction_reference` (or `transaction.reference`) equals the attempt's `reference`, or its `transaction` id (integer, or `transaction.id`) equals the attempt's `provider_transaction_id`. A refund that matches no attempt is never stored.
3. **Recording:** upsert by `provider_refund_id` (`INSERT … ON CONFLICT (provider_refund_id) DO UPDATE` of `status`, `amount_minor`, `processed_at`, `last_checked_at`), with `org_id`, `reservation_id` and `attempt_id` from the matched attempt. Status from Paystack: `processed` → `processed`, `failed` → `failed`, anything else → `pending`; amounts parsed leniently (integer or numeric string, minor units). `processed` sets `processed_at = now()` the first time. Audit `refund.record` (new row) or `refund.update` (status changed), actor null; an unchanged re-check writes only `last_checked_at` (no audit).
4. **Reservation status:** when processed refunds of a reservation sum to its `payment_amount_minor`, `reservations.payment_status` becomes `refunded` (conditional update in the same transaction as the upsert, audit `refund.update`). Partial refunds keep `paid`; `Reservation.refundedMinor` reports the processed sum.
5. **Webhook** (`providers.md` §10): `refund.pending|processing|processed|failed` events are claimed once per event and refund in `provider_events` and reconciled **by asking Paystack** (`GET /refund/{id}` when the payload has a refund id, else the paged list filtered by transaction reference), never trusted from the payload alone.
6. **Reconcile** (job `payments.refund_reconcile`): pending refunds older than 10 minutes with `last_checked_at` null or older than 30 minutes are re-checked with `GET /refund/{provider_refund_id}` and rule 2, 10 per run. When Paystack is not configured for the storefront (or only the log sender is active) the job changes no row and reports `ok` with `0` processed. When Paystack answers `404`, another error, or an answer that fails rule 2, only `last_checked_at` is written: the status never changes and no row is deleted; one warning line carries the refund row id only. One failing row never stops the rest of the batch.

### 10.7 Scheduled jobs (`src/jobs/`)

- Entry point: `GET /internal/cron/tick` (`api.md` §26), called by a Vercel Schedules path schedule every 5 minutes (`providers.md` §9). Jobs run one after another inside a **10-second budget** (the shared request timeout is 15 s); a job that cannot start with ≥ 3 s left is reported `skipped` and runs on the next tick. Each external call inside a job is wrapped in `tokio::time::timeout(remaining budget)`.
- **Lease** per job: `INSERT INTO app.job_leases (job) VALUES ($1) ON CONFLICT DO NOTHING; UPDATE app.job_leases SET leased_until = now() + interval '60 seconds', last_started_at = now() WHERE job = $1 AND (leased_until IS NULL OR leased_until < now()) RETURNING job` — zero rows = another run holds it (`skipped`). The finish update writes `last_finished_at`, `last_status`, `last_processed`, `last_error` (≤ 300 chars, no PII) and clears `leased_until`.
- Every job is idempotent and claims its rows with a conditional update or a unique insert, so two overlapping ticks never send twice.
- **Sends are at most once, on purpose:** the claim commits before anything is sent. A send that fails or times out is recorded (`notification_log`, the row's status columns) and is **not** retried; no job releases a claim or adds a retry, because that risks sending twice.

| Job | Cadence | Batch | Card |
|---|---|---|---|
| `reviews.auto_requests` | every tick | 20 | GE-10 |
| `chat.escalate` | every tick | all claimed, one digest | GE-13 |
| `chat.visitor_followup` | every tick | 20 | GE-13 |
| `chat.purge` | once per 23 h | expired tickets; `client_hash` cleared on conversations created more than 2 days ago; conversations whose `last_message_at` is older than 24 months; visitors with no conversation and `last_seen_at` older than 30 days | GE-13 |
| `payments.abandon` | every tick | all | GE-11 |
| `payments.refund_reconcile` | every tick | 10 | GE-11 |
| `guests.purge` | once per 23 h | restrictions lifted more than 24 months ago | GE-06 |
| `analytics.purge` | once per 23 h | events older than 395 days; salts older than 2 days | GE-12 |

"Once per 23 h" = the job runs only when `last_finished_at` is null or older than 23 hours.

### 10.8 Authorization (adds to §7)

**Support role** (`support`): runs guests' stays, messages, chat and reviews.

| Area | owner | admin | manager | support | cleaner / maintenance |
|---|---|---|---|---|---|
| Dashboard | full | full | full | check-ins, check-outs, pending requests, own reported tickets; `cleaningsDue` empty, `occupancy` null | as §7 |
| Calendar, availability, timeline (read) | ✓ | ✓ | ✓ | ✓ | – |
| Reservations: list, detail | ✓ | ✓ | ✓ | ✓ | – |
| Reservations: confirm, decline, check in, check out | ✓ | ✓ | ✓ | ✓ | – |
| Reservations: create, edit, cancel; blocks create/delete | ✓ | ✓ | ✓ | – | – |
| Properties (read, no secrets), listings (read, iCal fields null) | ✓ (secrets) | ✓ (secrets) | ✓ (secrets) | ✓ | as §7 |
| Property, listing, website, upload edits | ✓ | ✓ | ✓ | – | as §7 |
| Cleaning tasks | ✓ | ✓ | ✓ | – | as §7 |
| Maintenance tickets | all | all | all | create; see/comment on tickets they reported | as §7 |
| Contact messages (read, set status) | ✓ | ✓ | ✓ | ✓ | – |
| Chat inbox, replies, close/reopen, bot answers, canned replies | ✓ | ✓ | ✓ | ✓ | – |
| Reviews: list, hide/unhide, request a review | ✓ | ✓ | ✓ | ✓ | – |
| Guests: list, detail, restrict, lift | ✓ | ✓ | ✓ | – | – |
| Analytics | ✓ | ✓ | ✓ | – | – |
| Refunds recorded from Paystack and payment attempts (read on reservation; nobody creates refunds here, §10.6) | ✓ | ✓ | ✓ | ✓ | – |
| Team, audit, integrations, notification log, org settings | as §7 | as §7 | as §7 | – | – |
| Receives `booking_requested_staff`, `booking_cancelled` (staff copy), `chat_waiting_staff` | ✓ | ✓ | ✓ | ✓ | – |

Team rules: owner, admin and manager may invite `support`; owner and admin may change a member to or from `support` (an admin only among manager, support, cleaner, maintenance). `support` cannot invite. Property secrets: `support` never sees `wifiPassword`/`doorCode`. A role that may not use an area gets `403`; a row of another org stays `404`.

### 10.9 Analytics (service: `features/analytics/`)

1. **First party only.** No cookie, no third-party script, no `localStorage` id. The web sends one beacon per page view to its own route; the API stores one row in `analytics_events`.
2. **Never stored:** IP address, user agent, full referrer URL, query strings, booking refs, review tokens, user ids. The IP and user agent reach the API (server-to-server, `api.md` §27) only to compute the hash and the device class; they are not logged (`tracing` fields exclude the body) and are dropped after the insert.
3. **Visitor hash** = first 32 hex chars of the salted hash, computed in SQL exactly as `left(encode(sha256(s.salt || convert_to($ip || '|' || $user_agent, 'UTF8')), 'hex'), 32)` (`s.salt` is `bytea`; `||` of two `bytea` values). `salt_of_today` = `analytics_salts.salt` for the storefront-local day (analytics is storefront only), created on first use with the 32 bytes of two uuid v4 from Rust, `INSERT … ON CONFLICT DO NOTHING` then re-read. Salts are deleted after 2 days, so a hash cannot be linked across days or recomputed. "Visitors" in reports = distinct `(day, visitor_hash)` pairs (daily unique visitors, summed over the range).
4. **Path normalisation** (allow-list; anything else becomes `/other`): `/`, `/homes`, `/spaces`, `/homes/{slug}`, `/homes/{slug}/book`, `/about`, `/experiences`, `/corporate`, `/contact`, `/privacy`, `/terms`, `/refund-policy`, `/sign-in`, `/sign-up`, `/verify`, `/forgot-password`, `/account`; `/bookings` and every `/bookings/…` → `/bookings`; `/reviews` and every `/reviews/…` → `/reviews`. `{slug}` must match the slug rule (`data-model.md` §9.3) and is kept (slugs are public). Trailing slashes removed, lowercased. `property_id` is set for `/homes/{slug}` and `/homes/{slug}/book` when the slug is a published property of the storefront (spaces use the same path).
5. **Referrer** = lowercase host of the `referrer` URL; `null` when empty, unparseable, or one of the site's own hosts (`WEB_URL` host, its `www.` form). **Country** = the web's `x-vercel-ip-country` header value when it is two letters, else `null`. **Device** from the user agent: contains `iPad` or `Tablet`, or `Android` without `Mobile` → `tablet`; contains `Mobi` → `mobile`; else `desktop`.
6. **Dropped, never stored:** missing or empty user agent; bots (case-insensitive `bot|crawl|spider|slurp|preview|headless|lighthouse|pingdom|monitor|facebookexternalhit|whatsapp|telegram|curl|wget|python|go-http|java/|okhttp|axios|node-fetch|vercel`); requests whose `Sec-GPC: 1` or `DNT: 1` header was set (the web route drops them; the API refuses a body flagged `gpc: true`); more than 120 events per visitor hash per hour; paths that normalise to `/other` more than 1 000 times per day (stops path spraying).
7. **Retention:** events 395 days (13 months); salts 2 days (`analytics.purge`).
8. **Reports** read `analytics_events` and the operational tables (reservations, payment attempts, refunds, reviews, chat) in `features/analytics/repo.rs` with `org_id` filters. This is a read model: it never writes those tables and never calls another feature's repo functions.

### 10.10 What is public (adds to §9.5)

| Data | Public API (`/v1/public/*`) | Review link (`POST /v1/public/reviews/lookup`, `/submit`) | Chat visitor (`/v1/chat/visitor/*`, own conversation) | Never outside staff API |
|---|---|---|---|---|
| Reviews | per property: `rating { average, count, categories }`, `badge`; review list items `displayName`, `stayMonth` (`"YYYY-MM"`), `overall`, `comment` (published only) | property title, kind, cover photo, the stay's dates, the guest's first name, link status | – | reviewer's full name, email, phone, user id, booking ref, category scores per review, hidden reviews, hide reasons, who hid |
| Chat | – | – | own messages (body, author kind, staff first name, time), bot answers, greeting | other conversations, visitor ids, staff surnames/emails, contact details of others, escalation data |
| Guests and restrictions | – | – | – | everything (guest list, stats, likelihood, restriction kind/reason/dates) — even the restricted guest sees only the neutral sentence |
| Analytics | – | – | – | everything |
| Refunds | – | – | – | everything; the guest booking view shows only `payment.status` (`refunded` when fully refunded) |

The GE-07, GE-08 and GE-10 tests serialise every public, review-link and visitor response and assert that none of the "never" keys (camelCase: `email`, `phone`, `guestEmail`, `guestPhone`, `userId`, `guestUserId`, `bookingRef`, `hiddenReason`, `hiddenBy`, `visitorId`, `contactEmail`, `contactPhone`, `hiddenAt`, `liftReason`, `untilOn`) appears.

### 10.11 Seed additions (GE-23; local and preview only, same refusals as §9.6)

- Demo user `support@ebaar.example` (no phone, password `Change-Me-Demo-2026!`, verified by `seed:auth`) with role `support` in "Ebaar Homes".
- The six default bot answers of §10.2 and three canned replies (`Thanks for your message`, `Check-in details`, `Payment link`; plain factual bodies, no prices or promises).
- Chat: one open conversation waiting 2 hours with a contact email (escalation demo), one answered, one closed.
- Reviews: four published reviews on Osu Garden Flat (average ≥ 4.5, so it is `guest_choice`), one on Labone Courtyard House, one hidden review with a reason; one stay checked out 3 hours ago with no review request (the automatic-request demo); one checked-in stay with an open manual request.
- Restrictions: a suspended contact guest and a banned contact guest who holds a confirmed, unpaid website booking.
- Payments: attempts `paid`, `failed`, `abandoned`, `initialized`; one `processed` and one `pending` recorded refund on the paid attempt (as if reported by Paystack; made-up `provider_refund_id` values ≥ 900000000).
- Analytics: 30 days of `analytics_events` over a handful of paths, referrers, countries and devices, with generated hashes (no IP, no user agent).
- Idempotent: rerunning yields the same counts.


## 11. Bookable experiences (owner request, 2026-12-01)

An experience is an optional extra a guest adds to a website booking request. A fixed-price item joins the booking total at request time; a dynamic-price item waits for a staff quote after the request is accepted. The stay and its extras are paid in one Paystack payment, and a pending dynamic item blocks payment until it is quoted or declined.

### 11.1 Rules

1. Experiences belong to the storefront org. The public list and the booking picker show only `active` rows; a selection must use the reservation's currency, may not repeat an experience and is at most eight items.
2. A fixed experience has a positive price. At booking, its title, pricing mode, price and currency are copied into `app.reservation_experiences` with `quote_status = 'fixed'`, and the price adds to the total. A dynamic one starts `quote_status = 'pending'`, `unit_price_minor` null, and adds nothing yet.
3. `reservations.experiences_minor` is the sum of the fixed and quoted items; `reservations.total_minor` remains the stay subtotal plus that column. Quoting a dynamic item updates the add-on, `experiences_minor` and `total_minor` in one transaction; declining it changes neither money column.
4. A quote or decline is allowed only while the stay is `confirmed` and no payment attempt exists for the reservation. An existing `app.payment_attempts` row (any status other than `failed`) is `409 payment_started`; the guest must not be charged a stale amount. Owner, admin and manager may quote; support, cleaner and maintenance are `403`.
5. Payment start is refused with `422 experiences_pending` while any dynamic item is `pending`; the message is `We are confirming the price of your experiences.` A declined item never blocks and is never charged.
6. The guest's booking view shows each item, its title, mode, price (null while pending), status and note, plus `experiencesPending`; another guest's booking stays `404`. The staff reservation view shows the same plus who quoted it and when.
7. Deleting an experience is not offered: `active = false` hides it from new selections. Historical add-ons keep their title, mode, price and currency snapshot; a later title or price edit changes only future bookings.
8. The admin list sees active and inactive rows; the public list sees active only. Neither public response exposes `createdBy`, `updatedBy`, the internal ids of other orgs or the org id.
9. No image is required. `image_url` is an `https://` URL or a site-relative path; the public experiences page shows the photograph when set and a brand panel otherwise.
10. The website's experiences page is driven by the public list: up to twelve active experiences in `position, title` order, with the card's price line `From <currency> <amount>` for fixed items and `Price on request` for dynamic ones. The contact prefill keeps its static catalogue; cards link to the contact form's subject.

### 11.2 Migration 0020 (`0020_experiences.sql`, verbatim)

```sql
-- 0020_experiences.sql
-- Bookable experiences and the extras on a booking (data-model.md §11, api.md §31).
ALTER TABLE app.reservations
  ADD COLUMN experiences_minor bigint NOT NULL DEFAULT 0 CHECK (experiences_minor >= 0);

CREATE TABLE app.experiences (
  id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id       uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  title        text NOT NULL CHECK (length(btrim(title)) BETWEEN 3 AND 120),
  summary      text NOT NULL CHECK (length(btrim(summary)) BETWEEN 3 AND 300),
  pricing_mode text NOT NULL CHECK (pricing_mode IN ('fixed', 'dynamic')),
  price_minor  bigint CHECK (price_minor IS NULL OR price_minor > 0),
  currency     text NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
  image_url    text CHECK (image_url IS NULL OR image_url ~ '^(https://|/)'),
  position     integer NOT NULL DEFAULT 0 CHECK (position >= 0),
  active       boolean NOT NULL DEFAULT true,
  created_by   uuid REFERENCES app.users(id) ON DELETE SET NULL,
  updated_by   uuid REFERENCES app.users(id) ON DELETE SET NULL,
  created_at   timestamptz NOT NULL DEFAULT now(),
  updated_at   timestamptz NOT NULL DEFAULT now(),
  CHECK ((pricing_mode = 'fixed') = (price_minor IS NOT NULL))
);
CREATE UNIQUE INDEX experiences_title_key ON app.experiences (org_id, lower(title));
CREATE INDEX experiences_org_active_idx ON app.experiences (org_id, active, position, id);
CREATE TRIGGER experiences_updated_at BEFORE UPDATE ON app.experiences
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();

CREATE TABLE app.reservation_experiences (
  id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id           uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  reservation_id   uuid NOT NULL REFERENCES app.reservations(id) ON DELETE CASCADE,
  experience_id    uuid REFERENCES app.experiences(id) ON DELETE SET NULL,
  title            text NOT NULL CHECK (length(btrim(title)) BETWEEN 3 AND 120),
  pricing_mode     text NOT NULL CHECK (pricing_mode IN ('fixed', 'dynamic')),
  unit_price_minor bigint CHECK (unit_price_minor IS NULL OR unit_price_minor > 0),
  currency         text NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
  note             text CHECK (note IS NULL OR length(note) <= 500),
  quote_status     text NOT NULL CHECK (quote_status IN ('fixed', 'pending', 'quoted', 'declined')),
  quoted_at        timestamptz,
  quoted_by        uuid REFERENCES app.users(id) ON DELETE SET NULL,
  created_at       timestamptz NOT NULL DEFAULT now(),
  UNIQUE (reservation_id, experience_id),
  CHECK ((quote_status IN ('fixed', 'quoted')) = (unit_price_minor IS NOT NULL)),
  CHECK ((quote_status IN ('quoted', 'declined')) = (quoted_at IS NOT NULL)),
  CHECK ((quote_status = 'fixed') = (pricing_mode = 'fixed')),
  CHECK (quoted_by IS NULL OR quoted_at IS NOT NULL)
);
CREATE INDEX reservation_experiences_reservation_idx
  ON app.reservation_experiences (reservation_id, created_at);
CREATE INDEX reservation_experiences_pending_idx
  ON app.reservation_experiences (org_id) WHERE quote_status = 'pending';

-- The storefront's ten experiences, all dynamic until the owner sets a price (no invented prices).
-- Six carry the website's brand photographs; the rest show the brand panel.
INSERT INTO app.experiences (org_id, title, summary, pricing_mode, currency, image_url, position)
SELECT o.id, v.title, v.summary, 'dynamic',
       COALESCE((SELECT min(l.currency) FROM app.listings l
                  WHERE l.org_id = o.id AND l.status = 'active'), o.default_currency),
       v.image_url, v.position
  FROM app.organizations o
 CROSS JOIN (VALUES
   (0, 'Airport pickup and drop-off', 'A driver to meet you on arrival or take you to your flight.', '/experiences/airport.webp'),
   (1, 'Private transportation and car rentals', 'A car with a driver for the day, or a car to drive yourself during your stay.', '/experiences/transport.webp'),
   (2, 'Private chef and catering', 'A chef to cook in your apartment, or catering for a gathering in one of our spaces.', '/experiences/chef.webp'),
   (3, 'Grocery shopping and pre-arrival stocking', 'Your kitchen stocked before you arrive, from a list you send us.', NULL),
   (4, 'Spa and wellness', 'Massage and wellness treatments, arranged at your apartment or nearby.', '/experiences/wellness.webp'),
   (5, 'Additional housekeeping and laundry', 'Extra cleaning during your stay, and laundry.', NULL),
   (6, 'Guided tours and cultural experiences', 'Guided visits in and around Accra.', '/experiences/tours.webp'),
   (7, 'Romantic getaway packages', 'Flowers, a set table or a private dinner, arranged for your stay.', NULL),
   (8, 'Birthday and anniversary packages', 'Decorations, a cake or a meal to mark the day.', '/experiences/celebration.webp'),
   (9, 'Bridal and groom preparation packages', 'A calm place to get ready, with the services you ask for on the day.', NULL)
 ) AS v(position, title, summary, image_url)
 WHERE o.is_storefront
ON CONFLICT DO NOTHING;
```

The seed runs after the tables exist and only for the storefront org; `ON CONFLICT DO NOTHING` keeps it idempotent against the lower(title) unique index. Existing rows (a preview or a re-run) are untouched.

### 11.3 Payment and booking effects

- `POST /v1/guest/bookings` copies the selection into `app.reservation_experiences` in the same transaction as the reservation and adds the fixed prices to `total_minor`. The idempotency comparison includes the selected experience ids and notes.
- `POST /v1/guest/bookings/{ref}/pay` refuses while a dynamic item is pending, before resolving Paystack or writing an attempt.
- `PATCH /v1/reservations/{id}/experiences/{addonId}` quotes (`priceMinor`) or declines (`decline: true`) one pending dynamic item, updates `experiences_minor` and `total_minor`, and audits `reservation.experience_quote`.
- A fixed-only selection keeps today's flow exactly; no extra step appears.

---

## 12. Notifications (lane L13, `development-plan.md` §16)

### 12.1 Rules added

1. `notification_log` stays **one row per message to one recipient on one channel**. Each provider try is a `notification_attempts` row (`seq` 1..2, the second only for a fallback, `providers.md` §13.3); each status input (send answer, webhook, reconcile) is a `notification_status_events` row. The log row mirrors its latest attempt (`provider`, `status`, `delivered_via`, `final_at`, `attempt_count`).
2. **Audit exemptions** (adds to §10.1 rule 2): `notification_attempts`, `notification_status_events`, `notifications` (in-app rows), `push_subscriptions` and `notification_preferences` writes are their own record and are not audited. `notification_settings` writes **are** audited (`notification_settings.update`, changed field names and values; none is secret). Provider changes keep `integration.*`.
3. No row of these tables stores a message body, a one-time code, a review token, a door code or an unmasked recipient. `notification_log.recipient_masked`/`recipient_hash` stay as §9.3. The OneSignal push subscription id is the only identifier from a browser that is stored.
4. Every query filters by `org_id` (the storefront for guest routes), except the two webhook look-ups, which filter by `(provider, provider_message_id)` **and** the storefront org.
5. Rust enums: `Provider` gains `Onesignal` (`onesignal`); `NotificationChannel` gains `Push` (`push`); `NotificationStatus` gains `Delivered`, `Undelivered`, `Expired`, `Bounced`, `Suppressed`. Every `match` on them is exhaustive with explicit arms (no wildcard). Text columns with CHECK lists (`route`, `delivered_via`, `source`, `audience`, `topic`, `surface`) map to Rust enums with `#[serde(rename_all = "snake_case")]` and explicit `as_str()`.

### 12.2 Migrations (verbatim; NT-02 owns both)

| File | Contents |
|---|---|
| `0021_notification_enums.sql` | new enum values only (an added value cannot be used in the transaction that adds it) |
| `0022_notifications.sql` | log columns, attempts, status events, settings (+ storefront default row), in-app notifications, push subscriptions, preferences |

```sql
-- 0021_notification_enums.sql
-- Notifications (lane L13), part 1 of 2: enum values only. Source of truth: data-model.md §12.2.
ALTER TYPE app.provider             ADD VALUE IF NOT EXISTS 'onesignal';
ALTER TYPE app.notification_channel ADD VALUE IF NOT EXISTS 'push';
ALTER TYPE app.notification_status  ADD VALUE IF NOT EXISTS 'delivered';
ALTER TYPE app.notification_status  ADD VALUE IF NOT EXISTS 'undelivered';
ALTER TYPE app.notification_status  ADD VALUE IF NOT EXISTS 'expired';
ALTER TYPE app.notification_status  ADD VALUE IF NOT EXISTS 'bounced';
ALTER TYPE app.notification_status  ADD VALUE IF NOT EXISTS 'suppressed';
```

```sql
-- 0022_notifications.sql
-- Notifications (lane L13), part 2 of 2: delivery attempts and history, routing settings, in-app
-- notifications, push subscriptions and preferences. Source of truth: data-model.md §12.2.

-- 1. The log row gains the routing summary. The inline CHECK of 0009 is named notification_log_provider_check.
ALTER TABLE app.notification_log DROP CONSTRAINT notification_log_provider_check;
ALTER TABLE app.notification_log
  ADD CONSTRAINT notification_log_provider_check
    CHECK (provider IN ('plunk','appstract_sms','onesignal','log')),
  ADD COLUMN event         text CHECK (event IS NULL OR event ~ '^[a-z_]+(\.[a-z_]+)+$'),
  ADD COLUMN route         text CHECK (route IS NULL OR route IN ('email','ghana_sms','international_sms','push')),
  ADD COLUMN delivered_via text CHECK (delivered_via IS NULL OR delivered_via IN ('email','sms','rcs','push')),
  ADD COLUMN attempt_count smallint NOT NULL DEFAULT 1 CHECK (attempt_count BETWEEN 1 AND 2),
  ADD COLUMN final_at      timestamptz,
  ADD COLUMN updated_at    timestamptz NOT NULL DEFAULT now();
CREATE TRIGGER notification_log_updated_at BEFORE UPDATE ON app.notification_log
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();
CREATE INDEX notification_log_org_event_idx ON app.notification_log (org_id, event, created_at DESC) WHERE event IS NOT NULL;

-- 2. One row per provider try.
CREATE TABLE app.notification_attempts (
  id                  uuid PRIMARY KEY DEFAULT gen_random_uuid(),   -- also the provider idempotency key
  org_id              uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  log_id              uuid NOT NULL REFERENCES app.notification_log(id) ON DELETE CASCADE,
  seq                 smallint NOT NULL CHECK (seq BETWEEN 1 AND 2),
  provider            text NOT NULL CHECK (provider IN ('plunk','appstract_sms','onesignal','log')),
  status              app.notification_status NOT NULL,
  provider_message_id text CHECK (provider_message_id IS NULL OR length(provider_message_id) BETWEEN 1 AND 200),
  delivered_via       text CHECK (delivered_via IS NULL OR delivered_via IN ('email','sms','rcs','push')),
  error_code          text CHECK (error_code IS NULL OR error_code ~ '^[a-z0-9_]+(\.[a-z0-9_]+)*$' AND length(error_code) <= 64),
  error               text CHECK (error IS NULL OR length(error) <= 200),
  segments            smallint CHECK (segments IS NULL OR segments BETWEEN 0 AND 100),
  encoding            text CHECK (encoding IS NULL OR encoding IN ('GSM-7','UCS-2')),
  cost_minor          bigint CHECK (cost_minor IS NULL OR cost_minor >= 0),
  cost_currency       text CHECK (cost_currency IS NULL OR cost_currency ~ '^[A-Z]{3}$'),
  refunded            boolean,
  test                boolean NOT NULL DEFAULT false,
  sent_at             timestamptz,          -- handed to the network (AppStract message.sent)
  delivered_at        timestamptz,
  final_at            timestamptz,
  next_check_at       timestamptz,          -- reconcile job (§12.4); NULL = no more checks
  check_count         smallint NOT NULL DEFAULT 0 CHECK (check_count BETWEEN 0 AND 10),
  created_at          timestamptz NOT NULL DEFAULT now(),
  updated_at          timestamptz NOT NULL DEFAULT now(),
  UNIQUE (log_id, seq),
  CHECK ((cost_minor IS NULL) = (cost_currency IS NULL))
);
CREATE TRIGGER notification_attempts_updated_at BEFORE UPDATE ON app.notification_attempts
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();
CREATE UNIQUE INDEX notification_attempts_provider_message_key
  ON app.notification_attempts (provider, provider_message_id) WHERE provider_message_id IS NOT NULL;
CREATE INDEX notification_attempts_due_idx
  ON app.notification_attempts (next_check_at) WHERE final_at IS NULL AND next_check_at IS NOT NULL;
CREATE INDEX notification_attempts_intl_idx
  ON app.notification_attempts (org_id, created_at) WHERE provider = 'onesignal';

-- 3. Status history: every send answer, webhook event and reconcile result.
CREATE TABLE app.notification_status_events (
  id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id            uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  attempt_id        uuid NOT NULL REFERENCES app.notification_attempts(id) ON DELETE CASCADE,
  source            text NOT NULL CHECK (source IN ('send','webhook','reconcile')),
  status            app.notification_status NOT NULL,
  provider_event_id text CHECK (provider_event_id IS NULL OR length(provider_event_id) BETWEEN 1 AND 200),
  error_code        text CHECK (error_code IS NULL OR error_code ~ '^[a-z0-9_]+(\.[a-z0-9_]+)*$' AND length(error_code) <= 64),
  occurred_at       timestamptz NOT NULL,
  recorded_at       timestamptz NOT NULL DEFAULT now(),
  applied           boolean NOT NULL      -- false when the monotonic rule kept the attempt's status
);
CREATE INDEX notification_status_events_attempt_idx ON app.notification_status_events (attempt_id, occurred_at, id);
CREATE UNIQUE INDEX notification_status_events_event_key
  ON app.notification_status_events (attempt_id, provider_event_id) WHERE provider_event_id IS NOT NULL;

-- 4. Routing switches, one row per org (owner writes; development-plan.md §16.2 N2).
CREATE TABLE app.notification_settings (
  org_id                    uuid PRIMARY KEY REFERENCES app.organizations(id) ON DELETE CASCADE,
  email_provider            app.provider NOT NULL DEFAULT 'plunk'
                            CHECK (email_provider IN ('plunk','onesignal')),
  ghana_sms_provider        app.provider NOT NULL DEFAULT 'appstract_sms'
                            CHECK (ghana_sms_provider IN ('appstract_sms','onesignal')),
  fallback_enabled          boolean NOT NULL DEFAULT true,
  international_sms_enabled boolean NOT NULL DEFAULT false,
  international_daily_cap   integer NOT NULL DEFAULT 100 CHECK (international_daily_cap BETWEEN 0 AND 2000),
  sms_country_prefixes      text[] NOT NULL DEFAULT ARRAY[
      '+1','+51','+52','+54','+55','+56',
      '+31','+32','+33','+34','+39','+41','+43','+44','+45','+46','+47','+48','+49',
      '+351','+352','+353','+354','+358',
      '+60','+63','+65','+66','+81','+82','+90','+91','+852','+853','+886','+971',
      '+61','+64']::text[]
                            CHECK (cardinality(sms_country_prefixes) <= 100
                                   AND (cardinality(sms_country_prefixes) = 0
                                        OR array_to_string(sms_country_prefixes, ',') ~ '^\+[1-9][0-9]{0,3}(,\+[1-9][0-9]{0,3})*$')
                                   AND NOT ('+233' = ANY (sms_country_prefixes))),
  otp_via_onesignal         boolean NOT NULL DEFAULT false,
  international_otp_enabled boolean NOT NULL DEFAULT false,
  push_enabled              boolean NOT NULL DEFAULT false,
  updated_by                uuid REFERENCES app.users(id) ON DELETE SET NULL,
  created_at                timestamptz NOT NULL DEFAULT now(),
  updated_at                timestamptz NOT NULL DEFAULT now(),
  CONSTRAINT notification_settings_intl_otp
    CHECK (NOT international_otp_enabled OR (international_sms_enabled AND otp_via_onesignal))
);
CREATE TRIGGER notification_settings_updated_at BEFORE UPDATE ON app.notification_settings
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();
INSERT INTO app.notification_settings (org_id)
  SELECT id FROM app.organizations WHERE is_storefront
  ON CONFLICT (org_id) DO NOTHING;

-- 5. In-app notifications (the bell). Guest feed = audience 'guest' (website); staff feed = 'staff' (admin).
CREATE TABLE app.notifications (
  id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id         uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  user_id        uuid NOT NULL REFERENCES app.users(id) ON DELETE CASCADE,
  audience       text NOT NULL CHECK (audience IN ('guest','staff')),
  event          text NOT NULL CHECK (event ~ '^[a-z_]+(\.[a-z_]+)+$'),
  title          text NOT NULL CHECK (length(btrim(title)) BETWEEN 1 AND 120),
  body           text NOT NULL DEFAULT '' CHECK (length(body) <= 500),
  link_path      text CHECK (link_path IS NULL OR (link_path ~ '^/[A-Za-z0-9/_?=&.%-]*$'
                                                   AND position('//' IN link_path) = 0
                                                   AND length(link_path) <= 300)),
  reservation_id uuid REFERENCES app.reservations(id) ON DELETE SET NULL,
  dedupe_key     text CHECK (dedupe_key IS NULL OR length(dedupe_key) BETWEEN 1 AND 200),
  read_at        timestamptz,
  created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX notifications_feed_idx   ON app.notifications (user_id, audience, created_at DESC, id);
CREATE INDEX notifications_unread_idx ON app.notifications (user_id, audience) WHERE read_at IS NULL;
CREATE UNIQUE INDEX notifications_dedupe_key ON app.notifications (user_id, dedupe_key) WHERE dedupe_key IS NOT NULL;

-- 6. Web push subscriptions (OneSignal subscription ids only; no user agent, no IP).
CREATE TABLE app.push_subscriptions (
  id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id          uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  user_id         uuid NOT NULL REFERENCES app.users(id) ON DELETE CASCADE,
  surface         text NOT NULL CHECK (surface IN ('web','admin')),
  subscription_id text NOT NULL CHECK (subscription_id ~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'),
  created_at      timestamptz NOT NULL DEFAULT now(),
  last_seen_at    timestamptz NOT NULL DEFAULT now(),
  revoked_at      timestamptz,
  UNIQUE (surface, subscription_id)
);
CREATE INDEX push_subscriptions_active_idx ON app.push_subscriptions (user_id, surface) WHERE revoked_at IS NULL;

-- 7. Preferences. A missing row means the default (enabled). Locked pairs are enforced in the service.
CREATE TABLE app.notification_preferences (
  user_id    uuid NOT NULL REFERENCES app.users(id) ON DELETE CASCADE,
  org_id     uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  audience   text NOT NULL CHECK (audience IN ('guest','staff')),
  topic      text NOT NULL CHECK (topic IN ('bookings','payments','reviews','chat','account')),
  channel    app.notification_channel NOT NULL,
  enabled    boolean NOT NULL,
  updated_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, org_id, audience, topic, channel)
);
```

Schema tests (NT-02, `tests/notifications_schema.rs`, negative first): a provider `'twilio'` on the log or an attempt is refused; `seq = 3` is refused; `'+233'` in `sms_country_prefixes` is refused; `'+44,+1'` style values pass and `'44'` fails; `international_otp_enabled = true` with `otp_via_onesignal = false` is refused; a `link_path` of `https://x`, `//evil` or `/a//b` is refused; a duplicate `(surface, subscription_id)` is refused; a duplicate `(provider, provider_message_id)` is refused while two NULL ids are allowed; the storefront has exactly one settings row with the defaults; `email_provider = 'appstract_sms'` is refused.

### 12.3 Attempt status machine (service: `features/notifications/status_repo.rs`)

`rank(queued) = 1`, `rank(sent) = 2`, final = `delivered`, `undelivered`, `failed`, `expired`, `bounced`, `suppressed`, `logged`, `skipped` (rank 3). An input is **applied** when the attempt is not final and the new rank ≥ the current rank, or when the attempt is `expired` and the new status is `delivered`. Applying a final status sets `final_at` (and `delivered_at` for `delivered`) and `next_check_at = NULL`, except a OneSignal SMS `delivered` without `delivered_via`, which sets `next_check_at = now() + 2 minutes` once. The log row is then updated from the attempt with the highest `seq` in the same statement transaction. The update is a single conditional `UPDATE … WHERE id = $1 AND (final_at IS NULL OR (status = 'expired' AND $2 = 'delivered')) RETURNING …`, so concurrent webhook and reconcile inputs cannot both apply.

### 12.4 Jobs (add to §10.7; registry order after `analytics.purge`)

| Job | Cadence | Batch | Card |
|---|---|---|---|
| `notifications.reconcile` | every tick | 10 attempts with `next_check_at <= now()` and `final_at IS NULL`, claimed with `UPDATE … SET next_check_at = <next step>, check_count = check_count + 1 … FOR UPDATE SKIP LOCKED`; at most 4 of them `onesignal` | NT-09 |
| `notifications.purge` | once per 23 h | in-app rows read more than 90 days ago or created more than 365 days ago; push subscriptions revoked more than 30 days ago; `provider_events` of `appstract_sms` and `onesignal` older than 30 days | NT-09 |

Reconcile steps: `next_check_at` is set at send time to `created_at + 10 min` for SMS attempts with a provider message id (AppStract and OneSignal), then 30 min, 2 h, 6 h, 25 h after `created_at`; after the 25 h check a still non-final attempt gets `expired` (`source = 'reconcile'`). Email and push attempts get no `next_check_at` (they finish on stream events or stay `sent`). A provider error during a check records nothing and keeps the next step.

### 12.5 Authorization (adds to §7 and §10.8)

| Resource | O | A | M | S | C | X | Guest |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `notification_settings` read | ✓ | ✓ | ✓ | – | – | – | – |
| `notification_settings` write, route preview, OneSignal provider writes and tests | ✓ | – | – | – | – | – | – |
| delivery log list, detail, stats | ✓ | ✓ | ✓ | – | – | – | – |
| own staff feed, own staff preferences, own admin push subscriptions | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | – |
| own guest feed, preferences, web push subscriptions | every signed-in user (guest routes) |

A row of another user is `404`. Cleaners and maintenance have a staff feed but no event targets them in L13 (their feed is empty).

### 12.6 What is public (adds to §9.5 and §10.10)

`GET /v1/public/capabilities` adds the website OneSignal **App ID** (public by design: it is in the page SDK) when push is on and OneSignal is live, and the SMS-code prefixes (`api.md` §32.10). Nothing else from §12 is public.

## 13. Expenses (lane L14, `development-plan.md` §17)

Bills and repairs that the owner pays for a property, recorded by staff under Maintenance & bills. Expenses are the cost side of Finance (`api.md` §34). An expense is never a payment, a refund or a ticket's `costMinor`.

### 13.1 Rules

1. **Property required.** Each expense belongs to one property of the org (`property_id`, with no `ON DELETE` action, so a property with expenses cannot be deleted). A property with expenses is archived, not deleted.
2. **Bills need a period.** Categories of the `bill` group need `period_start` and `period_end`, both set or both null; the end is on or after the start and at most 366 days later. A bill without a period is `422 billing_period_required`. Repairs and supplies have no period.
3. **Categories and groups.** The category list is fixed by the CHECK in §13.2. Groups (Rust `ExpenseCategory::group()`, mirrored in `validation/expenses.ts`): `bill` = `electricity`, `water`, `gas`, `internet`, `tv_subscription`, `waste_collection`, `service_charge`, `security_service`, `generator_fuel`, `property_rates`; `repair` = `bulb_replacement`, `ac_service`, `plumbing`, `electrical_repair`, `painting`, `pest_control`, `appliance_repair`, `carpentry`, `locksmith`, `roofing`, `generator_service`, `water_tank_cleaning`, `landscaping`, `deep_cleaning`; `supply` = `cleaning_supplies`, `toiletries`, `linens`, `furniture`; `other` = `payment_fees`, `other`. A new category needs a migration.
4. **Currency per row.** Each expense has its own ISO 4217 currency (uppercase). Totals are per currency and are never summed across currencies.
5. **Amounts.** `amount_minor` is a positive integer in the currency's minor unit (pesewas for GHS).
6. **Ticket link.** `maintenance_ticket_id` is optional. The ticket must belong to the same org and the same property, else `422 ticket_property_mismatch`; a ticket of another org is `404`. Deleting the ticket keeps the expense (`ON DELETE SET NULL`). A ticket's `costMinor` is never counted in Finance, so a repair is counted once, as an expense.
7. **Payee.** `payee_name` (1 to 120 characters) and `payee_kind` (`vendor` or `person`). A person may be an individual tradesperson.
8. **Text.** `description` (up to 2000 characters) and `reference`, an invoice or receipt number (up to 80). Both optional.
9. **Dates.** `spent_on` is the calendar date the money was paid. Finance counts an expense by `spent_on`.
10. **Finance counts expenses only.** `expensesMinor` and `expensesByGroup` (`api.md` §34) sum `app.expenses` rows and nothing else.
11. **No files.** Receipt uploads are not stored in this release (`development-plan.md` §17.5).

### 13.2 Migration 0023 (verbatim; UT-01 owns `backend/crates/superhost/migrations/0023_expenses.sql`)

```sql
CREATE TABLE app.expenses (
  id                    uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id                uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  property_id           uuid NOT NULL REFERENCES app.properties(id),
  category              text NOT NULL CHECK (category IN (
    -- bills (billing period required)
    'electricity','water','gas','internet','tv_subscription','waste_collection','service_charge',
    'security_service','generator_fuel','property_rates',
    -- repairs and upkeep
    'bulb_replacement','ac_service','plumbing','electrical_repair','painting','pest_control',
    'appliance_repair','carpentry','locksmith','roofing','generator_service','water_tank_cleaning',
    'landscaping','deep_cleaning',
    -- supplies and other
    'cleaning_supplies','toiletries','linens','furniture','payment_fees','other')),
  spent_on              date NOT NULL,
  amount_minor          bigint NOT NULL CHECK (amount_minor > 0),
  currency              char(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
  payee_name            text NOT NULL CHECK (char_length(payee_name) BETWEEN 1 AND 120),
  payee_kind            text NOT NULL CHECK (payee_kind IN ('vendor','person')),
  description           text NOT NULL DEFAULT '' CHECK (char_length(description) <= 2000),
  reference             text NOT NULL DEFAULT '' CHECK (char_length(reference) <= 80),
  period_start          date,
  period_end            date,
  maintenance_ticket_id uuid REFERENCES app.maintenance_tickets(id) ON DELETE SET NULL,
  created_by            uuid NOT NULL REFERENCES app.users(id),
  created_at            timestamptz NOT NULL DEFAULT now(),
  updated_at            timestamptz NOT NULL DEFAULT now(),
  CHECK ((period_start IS NULL) = (period_end IS NULL)),
  CHECK (period_end IS NULL OR (period_end >= period_start AND period_end - period_start <= 366))
);
CREATE INDEX expenses_org_spent_idx    ON app.expenses (org_id, spent_on DESC, id);
CREATE INDEX expenses_org_property_idx ON app.expenses (org_id, property_id, spent_on);
CREATE INDEX expenses_org_category_idx ON app.expenses (org_id, category);
CREATE TRIGGER expenses_updated_at BEFORE UPDATE ON app.expenses FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();
```

Text plus a CHECK, not a PG enum: adding a value later needs its own migration (the 0021 lesson). The service enforces the period rule and the ticket rule of §13.1; the database enforces the shape. UT-01 merges after NT-02 (`depends_on`), so 0023 never reaches an environment before 0021 and 0022.

### 13.3 Authorization (adds to §7 and §10.8)

S = support, C = cleaner, X = maintenance. Routes parse only; the service enforces this table.

| Action | owner | admin | manager | S, C, X |
|---|:-:|:-:|:-:|:-:|
| list, summary, read one | ✓ | ✓ | ✓ | `403` |
| create, update | ✓ | ✓ | ✓ | `403` |
| delete | ✓ | ✓ | `403` | `403` |

A property, ticket or expense of another org is `404` (tests create the foreign rows with `insert_other_org`). No expense field appears in any guest or public response (`data-model.md` §9.5).

### 13.4 Audit actions (§6)

`expense.create`, `expense.update` (changed field names and values; the payee name is kept as org-internal data, like guest contact details in §6) and `expense.delete` (the deleted row's fields). Each write is one transaction with one audit row (AGENTS.md §2.6). Reads are not audited.

### 13.5 Retention

Expense rows are financial records, kept for **6 years** after `spent_on`. This release adds no purge job: a row leaves the table only through an audited `expense.delete`. A later card that adds an automatic purge writes one audit row per run (the §10.7 pattern). Until that job ships, PR-10 must not say that a job enforces the 6 years.

### 13.6 Finance definitions (FN-01; `api.md` §34)

Per currency, over the report range (org-local days, half-open, as §28). Attempts count by `created_at` and refunds by `processed_at`, exactly as `/v1/analytics/payments` (§28), which stays unchanged.

| Term | Definition |
|---|---|
| Collected | Sum of `payment_attempts.amount_minor` with `status = 'paid'` (the §28 `successful` amount) |
| Refunds | Sum of `payment_refunds.amount_minor` with `status = 'processed'` and `processed_at` in range, even when the payment is outside the range |
| Net revenue | Collected − refunds |
| Running costs | Sum of `expenses.amount_minor` with `spent_on` in range (§13.1 rule 10) |
| Net after costs | Net revenue − running costs |
| Losses | `refunds` (above): the processed refunds whose `processed_at` is in range. Money kept from stays cancelled after payment is not a loss; it is shown under Cancelled after payment. |
| Cancelled after payment (information, not a loss) | `{ count, paidMinor, keptMinor }` for reservations with `cancelled_at` in range and a `payment_amount_minor`: `paidMinor` is their paid amount, and `keptMinor` is that amount minus the processed refunds with `processed_at < to`, never below 0. The kept money is already in Collected and Net revenue. |
| Missed (as of the request time) | Sum of `payment_attempts.amount_minor` of each reservation's latest `failed` or `abandoned` attempt created in range, for reservations that are no longer payable (`cancelled`, or hold expired) and have no `paid` attempt at any time. Never overlaps Outstanding. |
| Outstanding (as of the request time) | Sum of `reservations.total_minor` of every confirmed reservation that is not cancelled and has `payment_status = 'awaiting_payment'`, as of the request time, with no date filter. |
| Payments | Attempt counts by `created_at`: `successful`, `failed`, `abandoned`, `pending` (`initialized`), as §28 |
| Success rate | `successful` ÷ (`successful` + `failed` + `abandoned`) × 100, one decimal; `null` when the denominator is 0 (pending attempts are not final and are excluded) |
| Average booking value | Collected ÷ `successful` count, to the nearest minor unit; `null` when there is no successful payment |
