# API Contract — Ebaar Homes `/v1` (server `superhost-api`)

**Status:** frozen at G0; amended for the Ebaar Homes pivot (lane L10) in §15–§20, which win where they differ from §0–§14, and for guest engagement (lane L11) in §21–§30, which win over §0–§20, and for notifications (lane L13) in §32, which wins over §0–§31. Additive changes only (new optional field, new endpoint, new error code). Request changes via `docs/status/requests-<lane>.md`.
**Server:** `superhost-api` (Rust, Axum). **Callers:** server code of `apps/admin` (staff) and, from L10, server code of `apps/web` (public pages and guests). The browser never calls this API, except the public iCal feed, which channels fetch, and (from L11) the one chat WebSocket of §24, opened with a one-time ticket that a server action fetched.

## 0. Conventions

- JSON only, UTF-8, **camelCase** keys. Enum values are `snake_case` strings exactly as in `data-model.md` §4.
- Ids: uuid strings. Dates: `"YYYY-MM-DD"`. Times of day: `"HH:MM"` (24h). Instants: RFC 3339 UTC (`"2026-12-01T15:04:05Z"`).
- Money: `<name>Minor` integer + `currency` (`"USD"`). Never floats.
- Absent optional values are `null` in responses (keys always present). In `PATCH` bodies, omitted keys are unchanged; `null` clears a nullable field.
- Unknown request fields are rejected (`400 VALIDATION_ERROR`; serde `deny_unknown_fields`).
- Date ranges are half-open `[from, to)`.

### 0.1 Headers

| Header | Where | Value |
|---|---|---|
| `Authorization` | every `/v1` route except `/v1/public/*` | `Bearer <Better Auth JWT>` from the single auth host (§0.2). `/v1/guest/*` needs only a valid token; org routes additionally need membership |
| `Authorization` | `/internal/*` (not under `/v1`) | `Bearer <INTERNAL_SERVICE_TOKEN>`, compared in constant time; no JWT (§19) |
| `X-Org-Id` | every route marked **org** below | uuid of the active organization; caller must be a member. Never sent on `/v1/public/*`, `/v1/guest/*` or `/internal/*` (the storefront org is resolved server-side) |
| `Content-Type` | requests with a body | `application/json` |

### 0.2 Authentication (Rust is a resource server)

Admin obtains the token server-side with `auth.api.getToken({ headers: await headers() })` (Better Auth JWT plugin). Rust verifies:

- Algorithm **EdDSA (Ed25519)** only (Better Auth JWT plugin default). `none`/HS*/RS* rejected.
- Key from JWKS at `BETTER_AUTH_JWKS_URL` matched by `kid`; JWKS cached 10 min; one forced refetch on unknown `kid` (max once per 60 s).
- `iss == BETTER_AUTH_ISSUER`, `aud` contains `BETTER_AUTH_AUDIENCE` (both = admin origin; production `https://app.ebaarhomes.com`), `exp` required, 30 s leeway.
- `sub` = Better Auth user id (text). `email` and `name` claims are read to upsert `app.users` (lowercased email) on every authenticated request (`INSERT ... ON CONFLICT (auth_user_id) DO UPDATE ... WHERE email/name changed`).
- Any failure → `401 UNAUTHENTICATED`. Token contents never grant roles.

**One issuer, guests and staff (L10).** Production runs on one registrable domain: web `https://ebaarhomes.com`, admin `https://app.ebaarhomes.com`, API `https://api.ebaarhomes.com`. There is **one Better Auth deployment** (issuer = audience = `https://app.ebaarhomes.com`, JWKS `https://app.ebaarhomes.com/api/auth/jwks`; env unchanged: `BETTER_AUTH_ISSUER`, `BETTER_AUTH_AUDIENCE`, `BETTER_AUTH_JWKS_URL`) whose session cookie is scoped to `.ebaarhomes.com`, so guests and staff carry the same kind of token (`development-plan.md` §13.3). Who may do what is decided by data, never by the token:

| Route group | Token | Extra requirement |
|---|---|---|
| `/v1/public/*` | none | – |
| `/v1/guest/*` | any valid token | none (every user is a guest); no `X-Org-Id`; data scoped to `guest_user_id` = caller |
| every other `/v1` route | any valid token | `X-Org-Id` **must be the storefront org** and the caller must have an `app.members` row in it; any other org id (personal, legacy "Coastline Stays", unknown) → `403 FORBIDDEN`; missing/invalid header → `400` (review S5). `/v1/me` likewise lists only the storefront membership. Isolation stays `404`: a row owned by another org, requested through the storefront `X-Org-Id`, is `404` (repo `org_id` filters unchanged); only the *header* naming another org is `403` |

From L10 the `app.users` upsert also mirrors the claims `emailVerified`, `phoneNumber`, `phoneNumberVerified` (absent claim = false/null). The guest extractor is `GuestUser { user_id, email, email_verified, phone, phone_verified, name }` (the existing `AuthUser` plus the mirrored claims); it carries no org and no role.

**Org resolution (org routes):** missing/invalid `X-Org-Id` → `400 VALIDATION_ERROR`; caller not a member → `403 FORBIDDEN`. The resolved `{ userId, orgId, role }` is the `Actor` passed to every service.

### 0.3 Error envelope

Every non-2xx response:

```json
{ "error": { "code": "CALENDAR_CONFLICT", "message": "These dates overlap an existing reservation.", "details": { } } }
```

`details` is optional (omitted when empty), except that every error names its request in `details.requestId` (OP-01), so `details` is always present on an error.

**Request ids (OP-01).** Every response, success or error, carries `X-Request-Id`. The API keeps the caller's value when it is a UUID version 4 and generates a UUID version 4 otherwise. The access log writes one JSON line per request (`requestId`, `method`, `route` template, `status`, `latencyMs`, `orgId` when known) and never records headers, cookies, query strings or raw paths.

| Status | Code | When |
|---:|---|---|
| 400 | `VALIDATION_ERROR` | bad JSON, unknown field, invalid value. `details.fields: { "<field>": "<reason>" }` |
| 401 | `UNAUTHENTICATED` | missing/invalid/expired JWT |
| 403 | `FORBIDDEN` | member lacks the role for this action |
| 404 | `NOT_FOUND` | missing, other org, or not visible to this role |
| 409 | `CONFLICT` | uniqueness (pending invitation exists, already a member) |
| 409 | `CALENDAR_CONFLICT` | overlap; `details.conflicts: [{ "type": "reservation"\|"block", "id", "start", "end" }]` |
| 422 | `BUSINESS_RULE` | rule violated (last owner, invalid status transition, checklist incomplete, ical-sourced field edit). `details.rule: "<snake_case_rule>"` |
| 429 | `RATE_LIMITED` | too many requests for this caller or recipient (L10: one-time codes, booking requests). `details.retryAfterSeconds: <int>`; also a `Retry-After` header |
| 503 | `PROVIDER_NOT_CONFIGURED` | a one-time code was requested for a channel whose provider is not active outside development (`providers.md` §3). `details.channel: "email" \| "sms"` |
| 502 | `UPSTREAM_ERROR` | iCal fetch failed / unparseable |
| 500 | `INTERNAL_ERROR` | anything else; message is generic, never leaks internals |

### 0.4 Pagination

List endpoints marked **paged** accept `?limit=1..100` (default 50) and `?cursor=<opaque>`; they return:

```json
{ "data": [ ... ], "nextCursor": "eyJ0IjoiMjAyNi0xMi0wMVQxMDowMDowMFoiLCJpIjoiLi4uIn0" }
```

`nextCursor` is `null` on the last page. Cursor = base64url(no pad) JSON of the sort key (`{"t": <sort value>, "i": <id>}`); clients treat it as opaque. Non-paged lists also return `{ "data": [...] }` with `nextCursor: null`.

### 0.5 Roles shorthand

`O` owner · `A` admin · `M` manager · `C` cleaner · `X` maintenance · `any` = any member. Visibility rules from `data-model.md` §7 apply; an invisible row is `404`. Unless a row says otherwise, an operational route marked `M` also admits `A`; team routes spell out the admin limits in §3.

---

## 1. Health

### `GET /health` — no auth

```json
{ "status": "ok", "service": "superhost-api", "env": "production", "version": "0.1.0", "commit": null, "db": "ok" }
```

`version` is the crate version. `commit` is the deployed `VERCEL_GIT_COMMIT_SHA` (a string) when the platform sets it, otherwise `null` (OP-01). `db` is `"ok"` or `"unavailable"` (a 1 s `SELECT 1`); status stays 200 so previews without a DB still deploy.

---

## 2. Identity and onboarding

### `GET /v1/me` — auth, no org

```json
{
  "user": { "id": "uuid", "authUserId": "text", "email": "demo@superhost.app", "name": "Demo Host" },
  "memberships": [ { "orgId": "uuid", "orgName": "Coastline Stays", "role": "owner", "isPersonal": false } ],
  "pendingInvitations": 0
}
```

### `POST /v1/onboarding` — auth, no org. Idempotent.

Request `{ "orgName": "Ada's Stays" }` (optional; default `"<name or email local-part>'s Stays"`).

In one transaction: creates the personal org (`is_personal = true`, caller `owner`) if the caller has none; accepts every `pending` invitation whose email or phone equals the caller's verified contact (adds `members` rows, `status = accepted`, audit `invitation.accept`). Response `200` = same body as `GET /v1/me`, plus `"createdOrgId": "uuid" | null`.

**L10 change (EB-08):** onboarding never creates an org; `createdOrgId` is always `null` and the `orgName` field is accepted and ignored (kept for compatibility). It only accepts pending invitations, and only when the token's `emailVerified` is true (for an email invitation) or `phoneNumberVerified` is true (for a phone invitation). `GET /v1/me` lists memberships of non-personal orgs only and adds `"isStaff": true|false` (= at least one membership in the storefront org). A caller with no membership gets `200` with `memberships: []`; the admin shows its "No staff access" page.

---

## 3. Organization, members, invitations — all **org**

### `GET /v1/org` — any
```json
{ "id": "uuid", "name": "Coastline Stays", "isPersonal": false, "defaultCurrency": "USD", "timezone": "America/New_York", "createdAt": "…", "myRole": "owner" }
```

### `PATCH /v1/org` — O
`{ "name"?: string(1..120), "defaultCurrency"?: "USD", "timezone"?: "IANA name" }` → org.

### `GET /v1/org/members` — O, A, M
```json
{ "data": [ { "id": "memberId", "userId": "uuid", "email": "…", "name": "…", "role": "cleaner", "createdAt": "…" } ], "nextCursor": null }
```
`?role=cleaner` filter (used for assignee pickers).

### `PATCH /v1/org/members/{memberId}` — O, A
`{ "role": "manager" }` → member. An admin may only change a manager, cleaner or maintenance member to manager, cleaner or maintenance; changing an owner/admin or granting owner/admin → `403`. Demoting the last owner → `422 BUSINESS_RULE` `last_owner`.

### `DELETE /v1/org/members/{memberId}` — O, A; or any member removing themselves
`204`. An admin cannot remove an owner or another admin (`403`). Removing the last owner → `422 last_owner`. Open tasks/tickets assigned to the removed user get `assignee = null`.

### `GET /v1/org/invitations` — O, A, M
`{ "data": [ { "id", "email": "…" | null, "phone": "+233…" | null, "role", "status": "pending", "invitedBy": { "userId", "name" }, "createdAt" } ], "nextCursor": null }` (pending only). Exactly one of `email` and `phone` is set.

### `POST /v1/org/invitations` — O, A, M (only O may invite `owner` or `admin`)
Request `{ "email": "cleaner@example.com", "role": "cleaner" }` **or** `{ "phone": "+233241234567", "role": "cleaner" }` — exactly one contact, E.164 phone.
- If an `app.users` row with that contact exists **and that contact is verified**: adds member → `201 { "result": "member_added", "member": Member }`. Already a member → `409 CONFLICT`.
- Else: creates pending invitation → `201 { "result": "invited", "invitation": Invitation }`. Duplicate pending for the same contact → `409 CONFLICT`.
- An email invitation sends the `staff_invitation` email; a phone invitation sends the `staff_invitation_sms` SMS to a Ghana number. The invitation is saved whatever the send does.

### `DELETE /v1/org/invitations/{id}` — O, A, M → `204` (status `revoked`).

**L10 (EB-06):** after a pending invitation is created, the API sends the `staff_invitation` email through Plunk (`providers.md` §2.3) or the `staff_invitation_sms` SMS through AppStract (`providers.md` §4.4) after commit, matching the invitation's contact. The response adds `"emailStatus"` or `"smsStatus"`: `"sent" | "queued" | "skipped" | "failed"` on `result = "invited"` (absent on `member_added`; a phone invitation whose number is not `+233` is `skipped`). A failed or skipped message never fails the invite. `POST /v1/org/invitations/{id}/resend` (O, M) → `200 { "emailStatus" }` or `200 { "smsStatus" }`, rate-limited to 3 per invitation per hour (`429`).

### `GET /v1/contact-messages` — O, M
`?status=new|read|closed` (default all), optional `limit`/`cursor`, newest first.
```json
{ "data": [ {
  "id": "uuid", "name": "Ama Guest", "email": "ama@example.com", "phone": "024 123 4567",
  "subject": "Booking a stay", "message": "…", "status": "new",
  "handledBy": { "userId": "uuid", "name": "Ama Owner" } | null,
  "createdAt": "…", "updatedAt": "…"
} ], "nextCursor": null }
```

### `PATCH /v1/contact-messages/{id}` — O, M
`{ "status": "new" | "read" | "closed" }` → the message. Moving to `read` or `closed` sets `handledBy` to the caller; `new` clears it. Another org's message → `404`; cleaners/maintenance → `403`.


---

## 4. Properties — **org**

**Property** (full):
```json
{
  "id": "uuid", "name": "Dune House",
  "address": { "line1": "12 Dune Rd", "line2": "", "city": "Montauk", "region": "NY", "postalCode": "11954", "countryCode": "US" },
  "timezone": "America/New_York",
  "bedrooms": 3, "bathrooms": 2, "halfBathrooms": 0, "maxGuests": 6,
  "checkInTime": "15:00", "checkOutTime": "11:00",
  "wifiName": "DuneHouse", "parkingInfo": "Driveway, 2 cars", "houseRules": "No parties.",
  "amenities": ["wifi", "hot_tub", "parking"], "notes": "",
  "access": { "visible": true, "wifiPassword": "sandy-toes-42", "doorCode": "4821" },
  "listingCount": 2, "coverPhotoUrl": "https://…" ,
  "archivedAt": null, "createdAt": "…", "updatedAt": "…"
}
```
`access.visible = false` ⇒ `wifiPassword` and `doorCode` are `null` (role rule in `data-model.md` §7). `coverPhotoUrl` = newest image upload on the property, or `null`.

| Method | Path | Roles | Body → Response |
|---|---|---|---|
| GET | `/v1/properties?includeArchived=false` | any | `{ data: Property[] }` (summary: same shape, `access` always `{visible:false,…null}` in lists) |
| POST | `/v1/properties` | O, M | `PropertyInput` → `201 Property` |
| GET | `/v1/properties/{id}` | any | `Property` |
| PATCH | `/v1/properties/{id}` | O, M | partial `PropertyInput` → `Property` |
| DELETE | `/v1/properties/{id}` | O, M | `204`; sets `archived_at` (soft). Archived properties reject new reservations/blocks/tasks (`422 property_archived`) |
| GET | `/v1/properties/{id}/checklist` | any | `{ data: [ { "id", "position", "label" } ] }` |
| PUT | `/v1/properties/{id}/checklist` | O, M | `{ "items": [ { "label": "Strip beds" } ] }` (0..50, replaces all, positions 0..n) → same as GET |

**PropertyInput:** `{ name, kind?: "apartment" | "space", spaceType?: "pool" | "event_space" | "garden" | "rooftop" | "terrace" | "courtyard" | "meeting_room" | "studio" | "kitchen" | "other", address?: {line1,line2,city,region,postalCode,countryCode}, timezone?, bedrooms?, bathrooms?, halfBathrooms?, maxGuests?, checkInTime?, checkOutTime?, wifiName?, wifiPassword?, doorCode?, parkingInfo?, houseRules?, amenities?: string[] (≤200, each 1..40 chars), notes? }`. `name` required on POST. `kind` defaults to `apartment`; a `space` is a bookable pool, garden, event room or similar, priced like an apartment through its direct listing but shown in days rather than nights on the website. Timezone validation (no tz database dependency): `UTC` or matches `^[A-Za-z_]+(/[A-Za-z0-9_+-]+){1,2}$`; admin offers a select of common IANA zones. Times are `HH:MM`.

---

## 5. Listings — **org**

**Listing:**
```json
{
  "id": "uuid", "propertyId": "uuid", "propertyName": "Dune House",
  "channel": "airbnb", "title": "Oceanfront Dune House", "externalUrl": "https://airbnb.com/rooms/1",
  "nightlyPriceMinor": 32500, "currency": "USD", "status": "active",
  "icalImportUrl": "https://www.airbnb.com/calendar/ical/1.ics?s=…",
  "icalExportPath": "/v1/public/ical/3f2a…9c.ics",
  "lastSyncedAt": "…", "lastSyncStatus": "ok", "lastSyncError": null,
  "createdAt": "…", "updatedAt": "…"
}
```
`icalImportUrl` and `icalExportPath` are `null` for C/X. Admin builds the full export URL as `SUPERHOST_API_URL + icalExportPath`.

| Method | Path | Roles | Body → Response |
|---|---|---|---|
| GET | `/v1/listings?propertyId=` | any | `{ data: Listing[] }` |
| POST | `/v1/listings` | O, M | `{ propertyId, channel, title, externalUrl?, nightlyPriceMinor, currency?(default org), status?(default draft), icalImportUrl? }` → `201 Listing` |
| GET | `/v1/listings/{id}` | any | `Listing` |
| PATCH | `/v1/listings/{id}` | O, M | partial (no `propertyId`) → `Listing` |
| DELETE | `/v1/listings/{id}` | O, M | `204`; `422 listing_has_reservations` if any non-cancelled reservation exists (pause it instead) |
| POST | `/v1/listings/{id}/ical/rotate-token` | O, M | `{}` → `Listing` (new `icalExportPath`) |
| POST | `/v1/listings/{id}/ical/sync` | O, M | `{}` → `IcalSyncResult` |

URLs (`externalUrl`, `icalImportUrl`) must be `https://`, ≤2048 chars.

### 5.1 iCal import (`POST /v1/listings/{id}/ical/sync`)

- `422 ical_not_configured` if `icalImportUrl` is null.
- Fetch with reqwest: https only, 10 s timeout, ≤2 MiB body, ≤3 redirects, reject hosts resolving to private/loopback IPs. Failure → set `last_sync_status='error'`, `last_sync_error`, then `502 UPSTREAM_ERROR`.
- Parser (hand-written, `features/ical/parse.rs`): unfold lines (CRLF/LF + leading space/tab), read `BEGIN:VEVENT … END:VEVENT`; fields `UID`, `DTSTART`, `DTEND`, `SUMMARY`, `STATUS`. Dates `VALUE=DATE:YYYYMMDD` or date-times `YYYYMMDDTHHMMSS[Z]` (take the date part). Missing `DTEND` ⇒ `DTSTART + 1 day`. Skip `STATUS:CANCELLED`, events with `end <= start`, events ending before today−30.
- Mapping: `SUMMARY` containing `Not available` or `Blocked` (case-insensitive) ⇒ **block** (`source=ical`, reason = SUMMARY); otherwise ⇒ **reservation** (`source=ical`, `status=confirmed`, `guestName = "Airbnb guest"` for channel airbnb else `"<Channel> guest"`, `notes` = SUMMARY + DESCRIPTION's `Reservation URL`/`Phone Number (Last 4 Digits)` lines if present).
- Upsert by `(listing_id, external_uid)`; existing rows with changed dates are updated. ical-sourced rows for this listing whose UID is absent from the feed and whose `check_in/starts_on >= today` are cancelled (reservations → `cancelled`) / deleted (blocks).
- Each event is written in its own savepoint; an overlap is recorded in `conflicts` and skipped — the sync does not fail.
- Audit one `ical.sync` row (actor = caller) with counts.

```json
{ "listingId": "uuid", "syncedAt": "…", "reservationsCreated": 3, "reservationsUpdated": 1, "reservationsCancelled": 0,
  "blocksCreated": 1, "blocksDeleted": 0,
  "conflicts": [ { "uid": "abc@airbnb.com", "start": "2026-12-10", "end": "2026-12-12", "reason": "overlaps reservation 9b1…" } ] }
```

### 5.2 iCal export — `GET /v1/public/ical/{file}` — **no auth**

`{file}` = `<icalExportToken>.ics` (route captures the whole segment; handler strips `.ics`; Axum 0.8 has no partial-segment captures). Unknown token → `404` (plain JSON envelope). Response `200`, `Content-Type: text/calendar; charset=utf-8`, `Cache-Control: public, max-age=300`.

Body: `VCALENDAR` (`VERSION:2.0`, `PRODID:-//SuperHost//Calendar//EN`, `CALSCALE:GREGORIAN`) with one all-day `VEVENT` per non-cancelled reservation and block of the listing's **property**, from today−30 to today+365, **excluding** rows imported from this same listing's feed. `UID:<rowId>@superhost.app`, `DTSTAMP`, `DTSTART;VALUE=DATE:`, `DTEND;VALUE=DATE:`, `SUMMARY:Reserved` (reservations) / `SUMMARY:Blocked` (blocks). No guest PII. CRLF line endings, lines folded at 75 octets.

---

## 6. Reservations — **org**, O and M only (C/X → `403`)

**Reservation:**
```json
{
  "id": "uuid", "propertyId": "uuid", "propertyName": "Dune House", "listingId": "uuid", "channel": "airbnb",
  "source": "manual", "externalUid": null, "status": "confirmed",
  "guestName": "Jordan Lee", "guestEmail": "jordan@example.com", "guestPhone": null, "guestCount": 4,
  "checkIn": "2026-12-01", "checkOut": "2026-12-04",
  "startTime": "15:00" | null, "endTime": "11:00" | null, "sameDay": false, "nights": 3,
  "totalMinor": 97500, "currency": "USD", "notes": "",
  "checkedInAt": null, "checkedOutAt": null, "cancelledAt": null,
  "cleaningTaskId": null, "createdAt": "…", "updatedAt": "…"
}
```

| Method | Path | Body → Response |
|---|---|---|
| GET | `/v1/reservations?propertyId&listingId&status&from&to` **paged** | overlapping `[from,to)` when given; sorted `check_in ASC, id` → `{ data: Reservation[], nextCursor }` |
| POST | `/v1/reservations` | `{ listingId, guestName(1..120), guestEmail?, guestPhone?, guestCount?(1..50, ≤ property.maxGuests else 422 too_many_guests), checkIn, checkOut, status?: "tentative"\|"confirmed", totalMinor?, currency?, notes? }` → `201 Reservation`; overlap → `409 CALENDAR_CONFLICT` |
| GET | `/v1/reservations/{id}` | `Reservation` |
| PATCH | `/v1/reservations/{id}` | partial of POST minus `listingId`; dates re-checked for overlap. For `source=ical` only `notes` is editable (`422 ical_managed`). Not allowed when `checked_out`/`cancelled` (`422 invalid_transition`) |
| POST | `/v1/reservations/{id}/check-in` | `{}` → `Reservation`. From `tentative`/`confirmed` only |
| POST | `/v1/reservations/{id}/check-out` | `{}` → `{ "reservation": Reservation, "cleaningTask": CleaningTask }`. From `confirmed`/`checked_in`. Creates (or returns existing) **turnover** task: `scheduled_for = check_out` date, `status = scheduled`, items copied from the property checklist, assignee = assignee of the property's most recent turnover (else null). Idempotent via `UNIQUE(reservation_id)` |
| POST | `/v1/reservations/{id}/cancel` | `{}` → `Reservation`. From `tentative`/`confirmed`; frees the dates |

Transitions: `tentative → confirmed → checked_in → checked_out`; `tentative|confirmed → cancelled`; `confirmed → checked_out` allowed (missed check-in). Others → `422 invalid_transition`.

## 7. Blocks — **org**, O and M

**Block:** `{ "id", "propertyId", "listingId", "source": "manual", "externalUid": null, "startsOn": "2026-12-20", "endsOn": "2026-12-23", "reason": "Owner stay", "createdAt" }`

| Method | Path | Body → Response |
|---|---|---|
| GET | `/v1/blocks?propertyId&from&to` | `{ data: Block[] }` |
| POST | `/v1/blocks` | `{ listingId, startsOn, endsOn, reason? }` → `201 Block`; overlap → `409 CALENDAR_CONFLICT` |
| DELETE | `/v1/blocks/{id}` | `204`; `source=ical` → `422 ical_managed` |

## 8. Availability — **org**, O and M

### `GET /v1/availability?propertyId=…&from=YYYY-MM-DD&to=YYYY-MM-DD`
`listingId` may be given instead of `propertyId` (resolves its property). `to - from` must be 1..=370 days (`400`).

```json
{
  "propertyId": "uuid", "from": "2026-12-01", "to": "2027-01-01",
  "entries": [
    { "type": "reservation", "id": "uuid", "listingId": "uuid", "channel": "airbnb", "source": "ical", "status": "confirmed", "label": "Airbnb guest", "start": "2026-12-01", "end": "2026-12-04" },
    { "type": "block", "id": "uuid", "listingId": "uuid", "channel": "direct", "source": "manual", "status": null, "label": "Owner stay", "start": "2026-12-20", "end": "2026-12-23" }
  ],
  "days": [ { "date": "2026-12-01", "state": "booked", "checkIn": true, "checkOut": false } ]
}
```
`days` has one element per date in `[from,to)`; `state` ∈ `free|booked|blocked` (night of that date); `checkIn`/`checkOut` mark turnover days. Cancelled reservations are excluded.

---

## 9. Cleaning tasks — **org**

**CleaningTask:**
```json
{
  "id": "uuid", "kind": "turnover", "status": "scheduled", "scheduledFor": "2026-12-04",
  "property": { "id": "uuid", "name": "Dune House", "checkOutTime": "11:00", "checkInTime": "15:00", "address": { … },
                "access": { "visible": true, "wifiPassword": "…", "doorCode": "…" } },
  "reservationId": "uuid",
  "nextCheckIn": "2026-12-05",
  "assignee": { "userId": "uuid", "name": "Casey Clean" },
  "notes": "", "issueNote": "",
  "items": [ { "id": "uuid", "position": 0, "label": "Strip beds", "done": false, "doneAt": null } ],
  "progress": { "done": 0, "total": 7 },
  "photoCount": 0,
  "startedAt": null, "completedAt": null, "createdAt": "…", "updatedAt": "…"
}
```
`nextCheckIn` = earliest non-cancelled reservation `check_in >= scheduledFor` at the property, or `null`. Lists omit `items` (`items: []`) but include `progress`.

| Method | Path | Roles | Body → Response |
|---|---|---|---|
| GET | `/v1/cleaning-tasks?from&to&status&propertyId&assignee=me\|<userId>\|unassigned` **paged** | any (C: forced to own tasks) | sorted `scheduled_for ASC, id` |
| POST | `/v1/cleaning-tasks` | O, M | `{ propertyId, scheduledFor, assigneeUserId?, notes? }` → `201` (`kind=adhoc`, items from checklist) |
| GET | `/v1/cleaning-tasks/{id}` | O, M, assignee | `CleaningTask` |
| PATCH | `/v1/cleaning-tasks/{id}` | O, M | `{ scheduledFor?, assigneeUserId?(must be member with role cleaner/manager/owner, else 422 invalid_assignee), notes? }` |
| POST | `/v1/cleaning-tasks/{id}/status` | O, M, assignee | `{ "status": "in_progress"\|"done"\|"issue"\|"scheduled", "issueNote"? }` → `CleaningTask` |
| PATCH | `/v1/cleaning-tasks/{id}/items/{itemId}` | O, M, assignee | `{ "done": true }` → `CleaningTask` |

Transitions: `scheduled → in_progress → done`; `scheduled|in_progress → issue` (requires non-empty `issueNote`, else `400`); `issue → in_progress`; `done → in_progress` (O/M only, reopen). `→ done` requires every item done (`422 checklist_incomplete`). `in_progress` sets `startedAt` (first time), `done` sets `completedAt`.

## 10. Maintenance tickets — **org**

**Ticket:**
```json
{
  "id": "uuid", "property": { "id": "uuid", "name": "Harbor Loft" },
  "title": "Dishwasher leaking", "description": "…", "priority": "high", "status": "open",
  "assignee": { "userId": "uuid", "name": "Frank Fixit" } ,
  "vendorName": "Brooklyn Appliance Co", "costMinor": 18000, "costCurrency": "USD",
  "reportedBy": { "userId": "uuid", "name": "Casey Clean" }, "cleaningTaskId": null,
  "commentCount": 2, "photoCount": 1,
  "resolvedAt": null, "createdAt": "…", "updatedAt": "…"
}
```
**Comment:** `{ "id", "author": { "userId", "name" }, "body", "createdAt" }`

| Method | Path | Roles | Body → Response |
|---|---|---|---|
| GET | `/v1/maintenance-tickets?status&priority&propertyId&assignee=me\|<userId>\|unassigned&open=true` **paged** | any (C/X: only reported-by-me or assigned-to-me) | sorted priority desc (urgent first), `created_at DESC, id` |
| POST | `/v1/maintenance-tickets` | any | `{ propertyId, title, description?, priority?, assigneeUserId?(O/M only), vendorName?, costMinor?, costCurrency?, cleaningTaskId? }` → `201 Ticket` |
| GET | `/v1/maintenance-tickets/{id}` | visible | `{ "ticket": Ticket, "comments": Comment[] }` (oldest first) |
| PATCH | `/v1/maintenance-tickets/{id}` | O, M: all fields; X (assignee): `status`, `vendorName`, `costMinor`, `costCurrency` | → `Ticket`. `status=resolved` sets `resolvedAt`; leaving resolved clears it. `assigneeUserId` must be a member (any role except none) |
| POST | `/v1/maintenance-tickets/{id}/comments` | visible | `{ "body": "1..5000" }` → `201 Comment` |

Ticket status transitions are free among the four values.

## 11. Uploads — **org**

Binary upload happens browser → Vercel Blob (see `development-plan.md` §6). Rust only records metadata.

**Upload:** `{ "id", "entityType": "property", "entityId": "uuid", "kind": "image", "url": "https://….public.blob.vercel-storage.com/org/…/photo-a1b2.jpg", "pathname": "org/…", "contentType": "image/jpeg", "sizeBytes": 482113, "originalName": "IMG_2231.jpg", "caption": "", "uploadedBy": { "userId", "name" }, "createdAt" }`

| Method | Path | Roles | Body → Response |
|---|---|---|---|
| GET | `/v1/uploads?entityType&entityId` | can view entity | `{ data: Upload[] }` newest first |
| POST | `/v1/uploads` | property/listing: O, M · cleaning_task: O, M, assignee · maintenance_ticket: anyone who can view it | `{ entityType, entityId, url, pathname, contentType, sizeBytes, originalName?, caption? }` → `201 Upload` |
| PATCH | `/v1/uploads/{id}` | uploader, O, M | `{ caption }` → `Upload` |
| DELETE | `/v1/uploads/{id}` | uploader, O, M | `200 { "id", "url" }` — admin then deletes the blob with `del(url)` |

Validation: entity exists in org; `url` host matches `^[a-z0-9]+\.public\.blob\.vercel-storage\.com$` and scheme https; `pathname` starts with `org/<X-Org-Id>/<entityType>/<entityId>/`; content type and size per `data-model.md` §5.5; duplicate `url` → `409`. A property holds at most 10 images; an 11th returns `422 photo_limit`.

## 12. Dashboard — **org**

### `GET /v1/dashboard?date=YYYY-MM-DD`
`date` = the viewer's local "today" (admin always sends it, computed in the org timezone with `Intl.DateTimeFormat`); default when omitted = today in UTC.

```json
{
  "date": "2026-12-01",
  "checkIns":  [ ReservationSummary ],
  "checkOuts": [ ReservationSummary ],
  "cleaningsDue": { "count": 3, "items": [ CleaningTask ] },
  "openTickets": { "count": 4, "urgent": 1, "items": [ Ticket ] },
  "occupancy": { "from": "2026-12-01", "to": "2026-12-31", "bookedNights": 52, "availableNights": 90, "percent": 57.8 }
}
```
- `ReservationSummary` = `{ id, propertyId, propertyName, channel, guestName, guestCount, checkIn, checkOut, status }`.
- `checkIns`: non-cancelled reservations with `check_in = date`; `checkOuts`: `check_out = date`.
- `cleaningsDue`: tasks `status IN (scheduled,in_progress,issue)` and `scheduled_for <= date + 1` (overdue included), up to 10 items.
- `openTickets`: `status <> resolved`; items = top 5 by priority then age.
- `occupancy`: nights in `[date, date+30)` covered by non-cancelled reservations across non-archived properties ÷ (property count × 30); blocks count as unavailable (excluded from `availableNights`). `percent` one decimal; `0` when no properties.
- C/X: `checkIns`/`checkOuts` = `[]`, `occupancy = null`, `cleaningsDue` = own tasks, `openTickets` = visible tickets.

## 13. Audit — **org**, O and M

### `GET /v1/audit?entityType&entityId&actorUserId` **paged** (sorted `created_at DESC, id DESC`)
```json
{ "data": [ { "id": 1042, "action": "reservation.check_out", "entityType": "reservation", "entityId": "uuid",
              "actor": { "userId": "uuid", "name": "Demo Host" }, "changes": { "before": {…}, "after": {…} }, "createdAt": "…" } ],
  "nextCursor": null }
```
`actor` is `null` for system writes.

---

## 14. Route table (implementation checklist)

```
GET    /health
GET    /v1/me
POST   /v1/onboarding
GET    /v1/org                                PATCH /v1/org
GET    /v1/org/members                        PATCH|DELETE /v1/org/members/{memberId}
GET    /v1/org/invitations                    POST /v1/org/invitations      DELETE /v1/org/invitations/{id}
GET    /v1/properties                         POST /v1/properties
GET|PATCH|DELETE /v1/properties/{id}
GET|PUT /v1/properties/{id}/checklist
GET    /v1/listings                           POST /v1/listings
GET|PATCH|DELETE /v1/listings/{id}
POST   /v1/listings/{id}/ical/sync            POST /v1/listings/{id}/ical/rotate-token
GET    /v1/public/ical/{file}
GET    /v1/reservations                       POST /v1/reservations
GET|PATCH /v1/reservations/{id}
POST   /v1/reservations/{id}/check-in|check-out|cancel
GET    /v1/blocks                             POST /v1/blocks               DELETE /v1/blocks/{id}
GET    /v1/availability
GET    /v1/cleaning-tasks                     POST /v1/cleaning-tasks
GET|PATCH /v1/cleaning-tasks/{id}
POST   /v1/cleaning-tasks/{id}/status         PATCH /v1/cleaning-tasks/{id}/items/{itemId}
GET    /v1/maintenance-tickets                POST /v1/maintenance-tickets
GET|PATCH /v1/maintenance-tickets/{id}        POST /v1/maintenance-tickets/{id}/comments
GET    /v1/uploads                            POST /v1/uploads              PATCH|DELETE /v1/uploads/{id}
GET    /v1/dashboard
GET    /v1/audit
```

---

# Ebaar Homes pivot (L10)

Sections §15–§20 add the public website API, the guest API, staff booking actions, the integrations API and the internal routes. Data rules: `data-model.md` §9. Providers: `providers.md`. Validation schemas for every request body below go in `@superhost/validation` (`public.ts`, `guest.ts`, `bookings.ts`, `integrations.ts`, `website.ts`), mirroring this file exactly.

## 15. Public website API — no auth, storefront org only

Called by `apps/web` server components only (`SUPERHOST_API_URL` is server-only there too). The org is the storefront (`data-model.md` §9.2); nothing in the request selects an org. Only published properties exist here; an unpublished, archived or unknown slug is `404`. Responses contain only the fields of `data-model.md` §9.5 "Public".

**PublicProperty** (detail):
```json
{
  "slug": "osu-garden-flat", "kind": "apartment", "spaceType": null, "title": "Osu Garden Flat",
  "summary": "Two bedrooms around a shaded garden, ten minutes from Oxford Street.",
  "description": "…plain text, paragraphs separated by blank lines…",
  "location": { "neighbourhood": "Osu", "city": "Accra", "region": "Greater Accra", "countryCode": "GH" },
  "bedrooms": 2, "bathrooms": 1, "halfBathrooms": 0, "maxGuests": 4,
  "checkInTime": "15:00", "checkOutTime": "11:00",
  "amenities": ["wifi", "air_conditioning", "parking"], "houseRules": "No parties. No smoking indoors.",
  "minNights": 2, "maxNights": 30,
  "nightlyPriceMinor": 95000, "currency": "GHS",
  "photos": [ { "url": "https://….public.blob.vercel-storage.com/org/…/garden-a1b2.jpg", "caption": "Garden" } ]
}
```
**PublicPropertySummary** (list) = `{ slug, kind, spaceType, title, summary, location, bedrooms, bathrooms, maxGuests, nightlyPriceMinor, currency, coverPhoto: { url, caption } | null }`. `kind` is `apartment` or `space`; `spaceType` is null for an apartment.

| Method | Path | Query / body → Response | Cache |
|---|---|---|---|
| GET | `/v1/public/properties` | `?checkIn&checkOut&guests&kind` (all optional; when both dates are given only properties free for the whole stay with `maxGuests ≥ guests` are returned; `kind=apartment|space` narrows the list) → `{ data: PublicPropertySummary[], nextCursor: null }` sorted by `published_at ASC` | `public, max-age=60` |
| GET | `/v1/public/properties/{slug}` | → `PublicProperty` | `public, max-age=60` |
| GET | `/v1/public/properties/{slug}/availability` | `?from&to` (`to - from` 1..=186 days, `from ≥ today − 1` in the property timezone) → `{ "from", "to", "days": [ { "date": "2026-12-01", "available": true } ] }` | `private, max-age=30` |
| GET | `/v1/public/properties/{slug}/quote` | `?checkIn&checkOut&guests` → `Quote` | `no-store` |
| GET | `/v1/public/capabilities` | → `{ "emailCodes": bool, "smsCodes": bool, "bookings": bool }` | `public, max-age=30` |
| POST | `/v1/public/contact` | `{ "name": 1..120, "email": valid, "phone"?: 3..40, "subject": 1..120, "message": 10..4000 }` → `201 { "received": true }`. Field errors → `400`; the same email may send once per 60 s and five times per hour → `429 RATE_LIMITED` with `details.retryAfterSeconds`; no storefront → `422 storefront_not_configured` | `no-store` |

- `available` is `false` for any night covered by a non-cancelled reservation (excluding expired holds) or a block, and for dates before today. No other detail is returned.
- **Quote:** `{ "available": true, "checkIn", "checkOut", "nights": 3, "guests": 2, "nightlyPriceMinor": 95000, "currency": "GHS", "lineItems": [ { "kind": "nights", "label": "3 nights × GHS 950.00", "amountMinor": 285000 } ], "totalMinor": 285000, "payment": { "required": false, "provider": null }, "problems": [] }`. A space's line item says `days` instead of `nights`; `nights` remains the internal count of calendar days. A space may quote `checkIn == checkOut` as one day (`nights: 1`); an apartment requires `checkOut > checkIn`. `problems` lists rule codes instead of erroring: `stay_length`, `too_many_guests`, `date_out_of_range`, `unavailable`; `available` = `problems` is empty. Malformed dates or `checkOut < checkIn` → `400`.
- **Capabilities:** `emailCodes` = Plunk row active (or `APP_ENV=development`); `smsCodes` = AppStract row active with a sender ID (or development); `bookings` = a storefront org exists with ≥ 1 published property. The web app hides any code option that is `false` and treats a failed call as all `false`.
- **Contact form:** the public write stores one `app.contact_messages` row in the storefront org. It never returns a message or a list; staff read them through the org inbox. The rate limit is keyed by the lowercased email, because the API does not trust a client-supplied IP through the website server action.

## 16. Guest API — guest token, no `X-Org-Id`

### `GET /v1/guest/me`
`{ "userId": "uuid", "name": "Ama Mensah", "email": "ama@example.com" | null, "emailVerified": true, "phone": "+233241234567" | null, "phoneVerified": false, "openRequests": 1 }`. A placeholder email (`@phone.ebaar.invalid`) is returned as `null`.

### `PATCH /v1/guest/me`
`{ "name": string(1..120) }` → same as GET. (Email and phone change through Better Auth, not here.) Audited as `user.update_name` with the storefront org.

**Booking** (guest view):
```json
{
  "ref": "EB-7K3Q9P", "status": "tentative",
  "property": { "slug": "osu-garden-flat", "kind": "apartment", "title": "Osu Garden Flat", "coverPhoto": { "url": "…", "caption": "" } | null,
                "location": { … }, "checkInTime": "15:00", "checkOutTime": "11:00",
                "address": null },
  "checkIn": "2026-12-10", "checkOut": "2026-12-13",
  "startTime": "15:00" | null, "endTime": "11:00" | null, "sameDay": false,
  "nights": 3, "guestCount": 2,
  "guestName": "Ama Mensah", "notes": "Arriving late.",
  "totalMinor": 285000, "currency": "GHS",
  "holdExpiresAt": "2026-11-28T14:00:00Z" | null,
  "payment": { "status": "not_required", "required": false, "provider": null },
  "cancelledBy": null, "cancelReason": "",
  "canCancel": true,
  "createdAt": "…", "confirmedAt": null, "cancelledAt": null
}
```
`startTime`/`endTime` are the guest's chosen access window (`HH:MM`); they may be `null` on older or staff-created bookings. A one-day space reports `sameDay: true`, one calendar `checkIn`, and its internal `checkOut` is the next day for occupancy. `payment.status` is `not_required`, `awaiting_payment`, `paid` or `refunded`; `payment.required` is true only while `awaiting_payment`, and `payment.provider` is `"paystack"` for a website payment. `address` = `{ "line1", "postalCode", "city" }` only when `status ∈ {confirmed, checked_in}`; otherwise `null`. `status` for an expired hold is reported as `"expired"` (a view value, not a database enum value) until the sweep cancels it, then `"cancelled"` with `cancelReason: "hold_expired"`. `canCancel` = `status == "tentative"`.

| Method | Path | Body → Response |
|---|---|---|
| GET | `/v1/guest/bookings?scope=upcoming\|past\|all` (default `all`) **paged** | own bookings, sorted `check_in DESC, id` → `{ data: Booking[], nextCursor }` |
| POST | `/v1/guest/bookings` | `BookingRequest` → `201 Booking`. Errors: `404` unknown/unpublished slug; `409 CALENDAR_CONFLICT` (`details.conflicts: []`); `422` with `rule` ∈ `stay_length`, `date_out_of_range`, `invalid_time`, `too_many_guests`, `contact_unverified`, `too_many_open_requests`, `storefront_not_configured`; `429 RATE_LIMITED` |
| GET | `/v1/guest/bookings/{ref}` | own → `Booking`; anyone else's → `404` |
| POST | `/v1/guest/bookings/{ref}/cancel` | `{}` → `Booking`; `422 contact_us_to_cancel` unless `tentative` |

### 16.5 Paystack payment
- `POST /v1/guest/bookings/{ref}/pay` — the booking's guest only; `confirmed` + `awaiting_payment`. Returns `{ "authorizationUrl": "https://checkout.paystack.com/…", "reference": "PAY-…" }`. A current attempt (30 minutes) is reused. Errors: `404`, `422 payment_not_due` / `already_paid` / `email_required`, `503 PROVIDER_NOT_CONFIGURED` when Paystack is not live.
- `POST /v1/guest/bookings/{ref}/pay/verify` — `{ "reference": "PAY-…" }` → `{ "paid": true, "ref": "EB-…", "reference": "PAY-…" }`. Paystack is asked server-side; the amount and currency must match the attempt. `422 payment_pending` or `payment_failed` when the charge is not successful.
- Webhook `POST /v1/public/webhooks/paystack` — raw body + `x-paystack-signature` (HMAC-SHA512 under the stored secret key). `charge.success` is verified with Paystack, settled once and acknowledged; a duplicate delivery changes nothing. `401` bad signature; `5xx` for a processing failure so Paystack retries.


**BookingRequest:** `{ "propertySlug": "osu-garden-flat", "checkIn": "2026-12-10", "checkOut": "2026-12-13", "startTime"?: "15:00", "endTime"?: "11:00", "guestCount": 2 (1..50), "guestName": string(1..120), "contactPhone"?: string (E.164, any country; stored as `guest_phone` for staff to call, defaults to the verified phone; **never used for SMS**), "notes"?: string(0..1000), "idempotencyKey": uuid }`. Idempotency (review S3): the key is stored in `reservations.idempotency_key` with `UNIQUE (guest_user_id, idempotency_key)`. The service looks it up **after** `lock_active_property` (so a double submit replays instead of colliding with its own hold): same key + same slug, dates and guest count → the existing booking with `200` (not `201`); same key + any different value → `422 idempotency_key_reused`; a unique violation on insert (concurrent race) → re-read and replay. `guest_email` = the caller's verified real email or `null`.

Side effects after commit: `booking_requested_guest` (email, if the caller's email is real and verified), `booking_requested_sms` (only to the caller's **verified** `app.users.phone`, and only if it is `+233`; never to `contactPhone`; review S6), `booking_requested_staff` (owners, admins and managers). Guest cancel sends `booking_cancelled` to the guest and staff.

## 17. Staff booking actions and website settings — **org**

### 17.1 Reservations (additions to §6)

- `Reservation` gains `"source": "website"` as a value and the keys `"bookingRef": "EB-…" | null`, `"guestUserId": "uuid" | null`, `"holdExpiresAt": "…" | null`, `"holdExpired": bool`, `"paymentStatus": "not_required" | "awaiting_payment" | "pending" | "paid" | "refunded"`, `"cancelledBy": "guest" | "staff" | "system" | null`, `"cancelReason": ""`, `"confirmedAt": "…" | null`.
- `GET /v1/reservations` gains filters `source=manual|ical|website` and `requests=true` (= `source=website AND status=tentative AND hold not expired`, sorted `hold_expires_at ASC`).
- `PATCH /v1/reservations/{id}` on a `source=website` row: only `notes`, `guestName`, `guestPhone` are editable (`422 website_managed` otherwise); dates change only by declining and asking the guest to request again.
- `POST /v1/reservations/{id}/confirm` — O, M. `{}` → `Reservation`. Only `source=website` + `tentative` (`422 invalid_transition`); expired hold → `422 hold_expired`. Sets `paymentStatus = "awaiting_payment"`. Race-safe per `data-model.md` §9.4 rule 5 (conditional update against `clock_timestamp()`). Sends `booking_confirmed` (+ `booking_confirmed_sms`) with the payment link. Manual tentative reservations keep using `PATCH { status: "confirmed" }`.
- `POST /v1/reservations/{id}/check-in` — O, M. A website booking that is not `paid` → `422 payment_required`; the guest pays from their booking page first.
- `POST /v1/reservations/{id}/decline` — O, M. `{ "reason": string(1..500) }` → `Reservation` (`cancelled`, `cancelledBy: "staff"`). Only `source=website` + `tentative`. Sends `booking_declined` (+ SMS).
- `POST /v1/reservations/{id}/cancel` on a website booking sets `cancelledBy: "staff"` and sends `booking_cancelled`.
- `GET /v1/dashboard` adds `"pendingRequests": { "count": 2, "items": [ReservationSummary + "bookingRef", "holdExpiresAt"] }` (top 5, soonest hold expiry first; `[]` and `0` for C/X).
- `GET /v1/availability` entries gain `"source": "website"` and `"bookingRef"`; expired holds are excluded.

### 17.2 Timeline availability (calendar redesign, EB-12) — O, M

`GET /v1/availability/timeline?from=YYYY-MM-DD&to=YYYY-MM-DD&propertyId=<uuid>&propertyId=…` (`propertyId` repeatable, optional = every non-archived property; `to - from` 1..=93 days, else `400`).

```json
{ "from": "2026-12-01", "to": "2027-01-01",
  "properties": [ { "id": "uuid", "name": "Osu Garden Flat", "published": true,
                    "entries": [ /* same Entry shape as §8, plus "bookingRef" and "holdExpiresAt" */ ] } ] }
```
Sorted by property name. No `days` array (the client derives cells).

### 17.3 Property website settings — O, M (read: any)

| Method | Path | Body → Response |
|---|---|---|
| GET | `/v1/properties/{id}/website` | `Website` |
| PUT | `/v1/properties/{id}/website` | `WebsiteInput` → `Website`. Audit `property.website` |

**Website:** `{ "propertyId", "slug": "osu-garden-flat" | null, "published": true, "publishedAt": "…" | null, "title": "", "summary": "", "description": "", "neighbourhood": "Osu", "minNights": 2, "maxNights": 30, "directListing": { "id", "status", "nightlyPriceMinor", "currency" } | null, "publicPhotoCount": 4, "publicUrlPath": "/homes/osu-garden-flat" | null, "problems": ["no_direct_listing" | "zero_price" | "no_public_photo" | "no_slug" | "archived"] }`.

**WebsiteInput:** `{ "slug": string(3..80, ^[a-z0-9]+(-[a-z0-9]+)*$) | null, "published": bool, "title": string(0..120), "summary": string(0..280), "description": string(0..5000), "neighbourhood": string(0..80), "minNights": 1..30, "maxNights": 1..90 }`. `published: true` requires a slug and exactly one active `direct` listing with `nightly_price_minor > 0` (`422 not_publishable`, `details.problems` adds `zero_price`); a missing photo is a warning only. Duplicate slug → `409 CONFLICT`. Unpublishing never touches existing bookings.

### 17.4 Uploads (addition to §11)

`PATCH /v1/uploads/{id}` accepts `{ "caption"?, "isPublic"?: bool, "position"?: 0..999 }`; `isPublic: true` only for `kind=image` on a `property` (`422 not_public_eligible`). `Upload` gains `"isPublic"`, `"position"`. `GET /v1/uploads` for a property sorts public images first by `position`, then newest.

### 17.5 iCal export (change to §5.2)

`PRODID:-//Ebaar Homes//Calendar//EN` (EB-01). `UID:<rowId>@superhost.app` is **unchanged**: changing UIDs would make every channel delete and re-import all events. Website bookings export as `SUMMARY:Reserved` like any reservation; tentative website requests with a live hold are exported too (the nights are held), expired holds are not.

## 18. Integrations and notification log — **org**

**ProviderSetting:**
```json
{ "provider": "plunk", "status": "active" | "disabled" | "error" | "not_configured",
  "mode": "live" | "log",
  "config": { "fromEmail": "bookings@ebaarhomes.com", "fromName": "Ebaar Homes", "replyTo": null },
  "secretLast4": { "apiKey": "9f2c" },
  "lastTestedAt": "…" | null, "lastTestError": null, "updatedAt": "…" | null, "updatedBy": { "userId", "name" } | null }
```
`not_configured` = no row. `mode` = `live` when the registry would use the real adapter, else `log` (the UI labels it "Log mode — messages are recorded, not sent"). A Paystack setting instead carries `config: { "mode": "test" | "live" }` and `secretLast4: { "testApiKey"?: "…", "liveApiKey"?: "…" }`; its `mode` is `live` in either Paystack mode when the selected key is usable.

| Method | Path | Roles | Body → Response |
|---|---|---|---|
| GET | `/v1/integrations` | O, M | `{ data: [ProviderSetting(plunk), ProviderSetting(appstract_sms), ProviderSetting(paystack)] }` (always all three) |
| PUT | `/v1/integrations/{provider}` | O | `{ "config": {…per provider…}, "secrets"?: { "apiKey": string(8..512) }, "enabled": bool }` → `ProviderSetting`. Paystack uses `{ "config": { "mode": "test" \| "live" }, "secrets"?: { "testApiKey"?: "sk_test_…", "liveApiKey"?: "sk_live_…" } }`; a legacy `apiKey` is still accepted and mapped by its prefix. Omitted `secrets` keeps every stored secret; `enabled: true` without the selected Paystack key (or any key for the other providers) → `422 secret_required`; Plunk requires `config.fromEmail`, AppStract requires `config.senderId` (1..11 alphanumeric) to enable (`400`). Unknown config or secret keys → `400`. Audit `integration.update` with field names |
| POST | `/v1/integrations/{provider}/test` | O | `{ "to": "owner@example.com" \| "+233…" }` for Plunk/AppStract, `{}` for Paystack → `{ "ok": bool, "status": NotificationStatus, "error": string \| null }`; sends a fixed test message (or checks Paystack's `/balance`) through the stored settings even when disabled, writes `last_tested_at`/`last_test_error`; message tests write `notification_log.test = true`, audit `integration.test`. 5 per hour per provider (`429`) |
| DELETE | `/v1/integrations/{provider}` | O | `204`; sets `status = disabled` and wipes `secret_*` and `secret_last4`. Audit `integration.disable` |
| GET | `/v1/notifications/log?channel&status&template&reservationId` **paged** | O, M | `{ data: [ { "id", "channel", "provider", "template", "recipient": "g***@example.com", "status", "providerMessageId", "error", "test", "reservationId", "createdAt" } ], nextCursor }` sorted `created_at DESC, id` |

`{provider}` path values: `plunk`, `appstract_sms`, `paystack` (else `404`). Secrets are never returned, logged, audited or echoed in errors.

## 19. Internal routes — `INTERNAL_SERVICE_TOKEN`, not under `/v1`

Mounted by the `api` crate at `/internal`. Auth: `Authorization: Bearer <INTERNAL_SERVICE_TOKEN>` compared in constant time; token unset or shorter than 32 chars → every call `401`. No JWT, no `X-Org-Id`; the org is the storefront. Caller: the Better Auth server (`@superhost/auth` config, running in `apps/admin` and in `apps/web` server code), server-side only. Responses never contain a code.

### 19.1 `POST /internal/otp`
Request (`deny_unknown_fields`): `{ "channel": "email" | "sms", "to": string, "code": "4..8 digits", "purpose": "sign-in" | "email-verification" | "phone-verification" | "password-reset" }`.
- `to`: email ≤ 254 with one `@` (any country); sms = E.164 `^\+[1-9]\d{7,14}$`, and must normalise to a Ghana mobile number (`providers.md` §4.1) else `400` with `details.fields.to = "sms_country_unsupported"`. Placeholder emails (`@phone.ebaar.invalid`) → `400`.
- Rate limits (from `notification_log`, by `recipient_hash` and template `otp_email`/`otp_sms`): **per recipient** ≥ 1 send in the last 30 s, or ≥ 5 in the last hour → `429` with `retryAfterSeconds`. **Per IP** limits live in Better Auth (`development-plan.md` §13.4), which sees the guest's IP through the trusted proxy header. **Global cap for SMS only** (that is where the cost is): ≥ 300 `otp_sms` sends across all recipients in the last hour → `429` for SMS, logged at `error` level with the count (the alert signal); email codes have no global cap, so an SMS flood can never lock guests out of email sign-in (review S13).
- `200 { "status": "sent" | "queued" | "logged" }`; provider refused → `502 UPSTREAM_ERROR` (row `failed`); provider not active outside development → `503 PROVIDER_NOT_CONFIGURED` (row `skipped`).

### 19.2 Removed

No invitation lookup route: account creation is open (every account starts as a guest), and staff access comes only from an accepted invitation (`data-model.md` §9.2).

### 19.3 Health
`GET /health` adds `"encryption": "configured" | "missing"`, `"encryptionKeyCheck": "<32 hex>" | null` (`providers.md` §0 key check; not secret) and `"internalToken": "configured" | "missing"` (no values).

## 20. Route table additions (L10)

```
GET    /v1/public/properties                  GET /v1/public/properties/{slug}
GET    /v1/public/properties/{slug}/availability
GET    /v1/public/properties/{slug}/quote     GET /v1/public/capabilities
GET    /v1/guest/me                           PATCH /v1/guest/me
GET    /v1/guest/bookings                     POST /v1/guest/bookings
GET    /v1/guest/bookings/{ref}               POST /v1/guest/bookings/{ref}/cancel
POST   /v1/reservations/{id}/confirm|decline
GET    /v1/availability/timeline
GET|PUT /v1/properties/{id}/website
POST   /v1/org/invitations/{id}/resend
GET    /v1/integrations                       PUT|DELETE /v1/integrations/{provider}
POST   /v1/integrations/{provider}/test
GET    /v1/notifications/log
POST   /internal/otp
```

---

# Guest engagement (L11)

Sections §21–§30 add the support role, the guest list and restrictions, reviews, chat (HTTP and WebSocket), the scheduler entry point, first-party analytics and recorded refunds (read-only; refunds are issued in the Paystack dashboard). Data rules: `data-model.md` §10. Providers: `providers.md` §8–§10. Validation schemas for every request body below go in `@superhost/validation` (`guests.ts`, `reviews.ts`, `chat.ts`, `analytics.ts`, `payments.ts`), mirroring this file exactly. Rules here win over §0–§20 where they differ.

## 21. Support role and caller tokens

### 21.1 Roles shorthand (adds to §0.5)

`S` = support. Unless a row below says otherwise, `S` is **not** admitted where §1–§20 say `M`. The full matrix is `data-model.md` §10.8. Changes to existing routes:

| Route | Before | From GE-04 |
|---|---|---|
| `GET /v1/reservations`, `GET /v1/reservations/{id}` | O, A, M | O, A, M, **S** |
| `POST /v1/reservations/{id}/confirm`, `/decline`, `/check-in`, `/check-out` | O, A, M | O, A, M, **S** |
| `POST /v1/reservations`, `PATCH /v1/reservations/{id}`, `POST …/cancel` | O, A, M | unchanged (`S` → `403`) |
| `GET /v1/availability`, `GET /v1/availability/timeline`, `GET /v1/blocks` | O, A, M | O, A, M, **S** |
| `POST /v1/blocks`, `DELETE /v1/blocks/{id}` | O, A, M | unchanged |
| `GET /v1/properties*`, `GET /v1/listings*`, `GET /v1/properties/{id}/website`, `GET /v1/uploads` | any | any; `S` gets `access.visible = false` and listing iCal fields `null` |
| `GET /v1/dashboard` | any | `S`: `checkIns`, `checkOuts`, `pendingRequests` as managers; `cleaningsDue` `{count:0,items:[]}`; `openTickets` = tickets they reported; `occupancy: null` |
| `GET /v1/cleaning-tasks*` and every cleaning write | any / O, A, M, assignee | `S` → `403` |
| `GET /v1/maintenance-tickets*`, `POST …/comments` | visible | `S` sees and comments on tickets they reported, like a cleaner |
| `GET /v1/contact-messages`, `PATCH /v1/contact-messages/{id}` | O, A, M | O, A, M, **S** |
| `POST /v1/org/invitations` | O, A, M (only O invites owner/admin) | may name `role: "support"` (O, A, M) |
| `PATCH /v1/org/members/{memberId}` | O, A | an admin may move members only among manager, support, cleaner, maintenance |
| `GET /v1/org/members`, invitations list, team writes, `/v1/audit`, `/v1/integrations*`, `/v1/notifications/log`, `PATCH /v1/org` | as before | `S` → `403` |

`MemberRole` everywhere (JSON, `@superhost/validation` `memberRoleValues`) gains `"support"`, ordered `owner, admin, manager, support, cleaner, maintenance`.

### 21.2 Server-to-server caller tokens (adds to §0.1)

| Header | Where | Value |
|---|---|---|
| `X-Web-Service-Token` | `/v1/chat/visitor/*` (§23.2), `POST /v1/web/analytics/page-views` (§27) | `WEB_SERVICE_TOKEN` (≥ 32 chars, same value on api and web, server-only), compared in constant time; unset or short → every call `401` |
| `X-Chat-Visitor` | `/v1/chat/visitor/*` | the visitor's `eb_chat` cookie value, 43 base64url chars (`^[A-Za-z0-9_-]{43}$`), else `400` |
| `X-Chat-Client` | `/v1/chat/visitor/*` | a salted hash of the client IP computed **by the web server**: the first 32 lowercase hex chars of HMAC-SHA256 with key `WEB_SERVICE_TOKEN` over `chat-client|<UTC date YYYY-MM-DD>|<ip>` (`ip` = first entry of `x-forwarded-for`, else `x-real-ip`, else `unknown`; Node `crypto`, no package). `^[0-9a-f]{32}$`, else `400`. The raw IP is never sent to the API; neither side logs the header. Used only for the per-client new-conversation limit (`data-model.md` §10.5.12) |
| `Authorization: Bearer <CRON_SECRET>` | `GET /internal/cron/tick` only (§26) | `CRON_SECRET` (≥ 32 chars), constant time; `INTERNAL_SERVICE_TOKEN` is **not** accepted there and `CRON_SECRET` is not accepted anywhere else |

The extractor is `WebService` (`auth/web_service.rs`, GE-05); routes that take it accept an **optional** guest JWT in `Authorization` (a signed-in visitor). A present but invalid JWT → `401`.

## 22. Guests — **org**, O, A, M (S, C, X → `403`)

### 22.1 Types

**GuestSummary:**
```json
{
  "id": "u_6f1c…uuid" ,
  "kind": "registered" | "contact",
  "name": "Ama Mensah",
  "email": "ama@example.com" | null, "emailVerified": true,
  "phone": "+233241234567" | null, "phoneVerified": false,
  "bookings": 4, "completedStays": 3, "upcoming": 1,
  "lastStayOn": "2026-10-14" | null,
  "firstSeenAt": "…", "lastSeenAt": "…",
  "restriction": { "id": "uuid", "kind": "suspended", "untilOn": "2027-01-15" | null } | null,
  "likelihood": { "score": 80, "level": "high" }
}
```
`id` is the guest key of `data-model.md` §10.3 (`u_<uuid>`, `e_<32 hex>`, `p_<32 hex>`). `name` = the user's name, else the most recent reservation's `guest_name`. `emailVerified`/`phoneVerified` are `false` for contacts. `restriction` is the strongest **active** one in the guest's restriction set (`data-model.md` §10.3), else `null`.

**GuestDetail** = GuestSummary plus:
```json
{
  "stats": {
    "nights": 9,
    "cancellations": { "byGuest": 0, "byStaff": 1, "expired": 1 },
    "paidSpend": [ { "currency": "GHS", "amountMinor": 855000 } ],
    "refunded":  [ { "currency": "GHS", "amountMinor": 0 } ],
    "ratingsGiven": { "count": 2, "average": 4.5 },
    "favouriteProperty": { "id": "uuid", "name": "Osu Garden Flat", "stays": 2 } | null
  },
  "likelihood": { "score": 80, "level": "high", "estimate": true,
                  "reasons": [ { "code": "stayed_before", "points": 25, "text": "Has stayed with us before." } ] },
  "reservations": [ { "id", "bookingRef": "EB-…" | null, "propertyId", "propertyName", "source", "status", "checkIn", "checkOut", "totalMinor", "currency", "paymentStatus", "cancelledBy" } ],
  "restrictions": [ Restriction ],
  "conversations": [ { "id": "uuid", "status": "open", "lastMessageAt": "…" } ]
}
```
`reservations`: newest `check_in` first, at most 100. `restrictions`: the guest's whole restriction set (`data-model.md` §10.3), newest first. `conversations`: chat conversations linked by `guest_user_id` (registered guests only), at most 20.

**Restriction:** `{ "id", "kind": "suspended" | "banned", "untilOn": "YYYY-MM-DD" | null, "reason", "active": bool, "createdBy": { "userId", "name" }, "createdAt", "liftedAt": null, "liftedBy": { "userId", "name" } | null, "liftReason": null }`.

### 22.2 Routes

| Method | Path | Body / query → Response |
|---|---|---|
| GET | `/v1/guests` **paged** | `?q` (1..120; matches name, email or phone, case-insensitive, `ILIKE` with `%` and `_` escaped) `&status=all\|active\|restricted` (default `all`; `active` = no active restriction) `&sort=last_seen\|bookings\|spend` (default `last_seen`, always desc, tie-break by `id`) → `{ data: GuestSummary[], nextCursor }`. `spend` sorts by the guest's paid minor units in the storefront's `default_currency` only (`0` when they paid nothing in it); currencies are never added together |
| GET | `/v1/guests/{id}` | → `GuestDetail`. Malformed key → `400`; unknown, staff, or no matching data → `404` |
| POST | `/v1/guests/{id}/restrictions` | `{ "kind": "suspended" \| "banned", "untilOn"?: "YYYY-MM-DD", "reason": string(3..500) }` → `201 { "restriction": Restriction, "affectedBookings": [ { "id", "bookingRef", "checkIn", "status" } ] }` (upcoming non-cancelled reservations of the guest, for staff to review). `untilOn` required for `suspended` (> today, ≤ today + 730, else `400`), forbidden for `banned` (`400`). Errors: `422 staff_member`; `409 CONFLICT` when the guest's restriction set holds an active restriction (lift it first) |
| POST | `/v1/guests/{id}/restrictions/{restrictionId}/lift` | `{ "reason": string(3..500) }` → `Restriction`. Already lifted → `422 invalid_transition`; an id outside this guest's restriction set (`data-model.md` §10.3) → `404` |

Audit: `guest.restrict` / `guest.lift`, `changes.after` = `{ kind, untilOn, guestKey }` (reasons are kept in the table, not copied into audit).

### 22.3 Likelihood reason texts

`base` "Starting estimate for every guest." · `stayed_before` "Has stayed with us before." · `returning_guest` "Has stayed twice or more." · `regular_guest` "Has stayed three times or more." · `recent_stay` "Stayed in the last 6 months." · `has_upcoming` "Has an upcoming booking." · `rated_highly` "Rated their stays 4 or more." · `rated_poorly` "Rated their stays 2 or less." · `cancels_often` "Cancelled two or more requests." · `never_stayed` "Has requests that expired or were declined, and no completed stay." · `restricted` "Restricted from new bookings."

### 22.4 Effects on guest routes (adds to §16)

- `POST /v1/guest/bookings`: a matching active restriction (`data-model.md` §10.3) → `422 BUSINESS_RULE`, `details.rule = "guest_restricted"`, message exactly **"We cannot take a booking request from this account right now. Please contact us."** Checked after validation and before `lock_active_property`; idempotent replays of a booking created before the restriction still replay.
- `POST /v1/guest/bookings/{ref}/pay`: an active **ban** → the same `422 guest_restricted` with the message **"Please contact us about this booking."**; a suspension does not block payment.
- Staff `Reservation` (§6, §17.1) gains `"guestRestriction": "suspended" | "banned" | null` (matching active restriction, by the same rule); `ReservationSummary` on the dashboard gains it too. Never on guest or public responses.

## 23. Chat over HTTP

### 23.1 Types

**ChatMessage:** `{ "id": 1042, "seq": 7, "authorKind": "visitor" | "bot" | "staff" | "system", "authorName": "Kofi" | null, "body": "…", "botAnswerId": "uuid" | null, "clientId": "uuid" | null, "createdAt": "…" }`. `authorName` = the staff user's first name for `staff`, `null` otherwise.

**VisitorConversation:** `{ "id": "uuid", "status": "open" | "closed", "contact": { "name": "Ama", "hasEmail": true, "hasPhone": false } | null, "waiting": bool, "lastSeq": 7, "messages": [ChatMessage] }` (`waiting` = `awaiting_since` is set). Visitors never receive their own contact values back, only whether one is stored.

**StaffConversation:**
```json
{
  "id": "uuid", "status": "open", "createdAt": "…", "lastMessageAt": "…", "lastSeq": 7,
  "awaitingSince": "…" | null, "firstStaffReplyAt": "…" | null, "firstPage": "/homes/osu-garden-flat" | null,
  "contact": { "name": "Ama", "email": "ama@example.com" | null, "phone": "+233…" | null },
  "guest": { "id": "u_…", "name": "Ama Mensah" } | null,
  "guestRestriction": "suspended" | "banned" | null,
  "preview": "first 120 chars of the last message",
  "closedAt": null, "closedBy": { "userId", "name" } | null
}
```
`guest.id` is the guest key; it is `null` for anonymous visitors. For `S`, `guest` is still shown (name only); the guest page itself stays O, A, M.

### 23.2 Visitor routes — `X-Web-Service-Token` + `X-Chat-Visitor` (+ optional guest JWT); no `X-Org-Id`

Called only by `apps/web` server actions. The org is the storefront. "The conversation" below is always the request's **current conversation** of `data-model.md` §10.5.1: a conversation linked to a guest is returned, written and ticketed only with that guest's JWT; any other request on the same browser sees `conversation: null` and its next message starts a new conversation.

| Method | Path | Body → Response |
|---|---|---|
| POST | `/v1/chat/visitor/session` | `{ "page": string(0..300) }` → `{ "greeting": "…", "botAnswers": [ { "id", "question" } ], "conversation": VisitorConversation \| null, "signedIn": bool, "staffOnline": bool, "socket": { "available": bool } }`. Upserts the visitor (§10.5.1) and, for a signed-in request, links the browser's open anonymous conversation if the guest has none (never re-links a conversation of another guest). `conversation` = the current one, else one closed < 24 h ago under the same rule (§10.5.13), else `null`; messages are the last 50. `staffOnline` per `data-model.md` §10.5.14 |
| GET | `/v1/chat/visitor/conversation?afterSeq=0` | → `{ "conversation": VisitorConversation \| null, "staffOnline": bool }` with messages `seq > afterSeq` (≤ 200). The polling fallback |
| POST | `/v1/chat/visitor/messages` | `{ "clientId": uuid, "body": string(1..2000, trimmed), "page"?: string(0..300) }` → `201 { "conversation": VisitorConversation }` (messages after the visitor's previous `lastSeq`: their message and any acknowledgement); same `clientId` again → `200` with the stored message |
| POST | `/v1/chat/visitor/quick-replies/{botAnswerId}` | `{ "clientId": uuid, "page"?: string }` → `201 { "conversation": VisitorConversation }`; inactive or unknown answer → `404` |
| POST | `/v1/chat/visitor/contact` | `{ "name": string(1..120), "email"?: email, "phone"?: string(3..40) }` (at least one of email/phone, else `400`; phone must normalise, else `400 fields.phone = "invalid_phone"`) → `200 { "conversation": VisitorConversation }`. A signed-in visitor may send only `name`; their verified email and phone are used |
| POST | `/v1/chat/visitor/read` | `{ "seq": int ≥ 0 }` → `204` (sets `visitor_read_seq` = max(current, min(seq, lastSeq)) on the current conversation, or the one closed < 24 h ago under the §10.5.13 rule) |
| POST | `/v1/chat/visitor/ticket` | `{}` → (the ticket records the JWT user, if any, and its socket follows the same rule) `{ "ticket": "43 chars", "socketUrl": "wss://api.ebaarhomes.com/v1/chat/socket", "expiresAt": "…" }`; `CHAT_SOCKET_URL` unset → `503 { code: "SOCKET_UNAVAILABLE" }` (the widget polls). 10 tickets per visitor per 10 minutes (`429`) |

Errors: missing/invalid `X-Web-Service-Token` → `401`; malformed `X-Chat-Visitor` → `400`; missing or malformed `X-Chat-Client` → `400`; rate limits of `data-model.md` §10.5.12 (including 10 new conversations per client hash per hour) → `429` with `retryAfterSeconds`; storefront missing → `422 storefront_not_configured`.

### 23.3 Staff routes — **org**, O, A, M, S (C, X → `403`)

| Method | Path | Body / query → Response |
|---|---|---|
| GET | `/v1/chat/summary` | → `{ "waiting": 3, "open": 7, "oldestWaitingSince": "…" \| null }` (sidebar badge) |
| GET | `/v1/chat/conversations` **paged** | `?status=waiting\|open\|closed\|all` (default `open`; `waiting` = `awaiting_since` set, oldest first; others `last_message_at DESC, id`) `&q` (name/email/phone of the contact) → `{ data: StaffConversation[], nextCursor }` |
| GET | `/v1/chat/conversations/{id}` | `?afterSeq=0&limit=1..200 (default 100)` → `{ "conversation": StaffConversation, "messages": ChatMessage[] }` (ascending `seq`; with `afterSeq=0` the **last** `limit` messages) |
| POST | `/v1/chat/conversations/{id}/messages` | `{ "clientId": uuid, "body": string(1..2000) }` → `201 { "message": ChatMessage, "conversation": StaffConversation }`; closed → `422 conversation_closed`; same `clientId` → `200` |
| POST | `/v1/chat/conversations/{id}/close` | `{}` → `StaffConversation`; already closed → `422 invalid_transition` |
| POST | `/v1/chat/conversations/{id}/reopen` | `{}` → `StaffConversation`; visitor has another open conversation → `409 CONFLICT` |
| POST | `/v1/chat/ticket` | `{}` → `{ "ticket", "socketUrl", "expiresAt" }` (staff ticket; same `503`/`429` rules, 10 per user per 10 minutes) |
| GET | `/v1/chat/bot-answers` | → `{ data: [ { "id", "question", "answer", "position", "active", "updatedAt" } ], nextCursor: null }` (by `position`) |
| POST | `/v1/chat/bot-answers` | `{ "question": 1..120, "answer": 1..1000, "active"?: bool }` → `201` answer (position = max + 1); more than 20 active → `422 too_many_answers` |
| PATCH | `/v1/chat/bot-answers/{id}` | partial `{ question?, answer?, active?, position?: 0..999 }` → answer |
| DELETE | `/v1/chat/bot-answers/{id}` | `204` |
| GET / POST / PATCH / DELETE | `/v1/chat/canned-replies[/{id}]` | same shape with `{ "title": 1..80, "body": 1..2000, "position"? }`; at most 50 (`422 too_many_replies`) |

Audit: `chat.close`, `chat.reopen`, `chat_bot_answer.*`, `chat_canned_reply.*` (field names only for updates). Messages are not audited (`data-model.md` §10.1.2).

### 23.4 Bot texts (fixed in `features/chat/texts.rs`)

- Greeting: **"Hello. Ask us anything about a stay, or pick a question below."**
- Acknowledgement, visitor with a contact (or signed in): **"Thanks. A member of the Ebaar Homes team will reply here."**
- Acknowledgement, no contact: **"Thanks. A member of the Ebaar Homes team will reply here. If you may leave, tap Talk to a person and leave an email or phone number so we can let you know when we answer."**
- System line for the contact form: **"<name> asked to talk to a person."**
- New conversations over the global cap: `429` with message **"Our chat is busy. Please use the contact page and we will reply by email."**

## 24. Chat WebSocket — the one browser-to-API connection

The browser may open exactly this socket (AGENTS.md §2.8 exception). It is **push-only**: messages are sent through the HTTP routes of §23 (via server actions); the socket only delivers new messages and inbox changes. Everything works without it (polling).

### 24.1 Connect

1. The web widget (or the admin inbox) calls its server action, which calls `POST /v1/chat/visitor/ticket` (or `POST /v1/chat/ticket`) and returns `{ ticket, socketUrl, expiresAt }` to the browser. No API URL is configured in browser code; the URL comes from this response.
2. The browser opens `new WebSocket(socketUrl)` (`GET /v1/chat/socket`, HTTP/1.1 upgrade). **Nothing in the URL** (no ticket, no ids).
3. The server checks `Origin` against `CHAT_ALLOWED_ORIGINS` (exact match, comma-separated list) **before** upgrading: missing or unlisted → `403` (no upgrade). Upgrade is refused with `503` when the instance already holds 500 sockets.
4. The first frame must be `{"type":"auth","ticket":"<43 chars>"}` within 5 seconds, else close `4408`. The ticket is consumed with `UPDATE app.chat_tickets SET used_at = now() WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now() RETURNING …` (60 s life, single use). Invalid, used or expired → close `4401`. A staff ticket additionally re-checks that the user is still a storefront member with role O, A, M or S (`4403` otherwise). A visitor socket is bound to the ticket's `visitor_id` **and** `guest_user_id` (null for an anonymous ticket) and delivers only that browser-and-person's current conversation (`data-model.md` §10.5.1), never a conversation linked to another guest.
5. Per identity at most 3 sockets per visitor and 5 per staff user per instance; the oldest is closed with `4000` when exceeded.

### 24.2 Frames (JSON text frames, UTF-8, ≤ 4 096 bytes; binary frames → close `4400`)

Client → server:

| Frame | Who | Meaning |
|---|---|---|
| `{"type":"auth","ticket":"…"}` | all | first frame only |
| `{"type":"resume","afterSeq":12}` | visitor | send own-conversation messages with `seq > afterSeq` (≤ 200), then live ones |
| `{"type":"watch","conversationId":"uuid","afterSeq":12}` | staff | one watched conversation at a time (a new `watch` replaces it); missed messages then live ones |
| `{"type":"unwatch"}` | staff | stop message delivery (inbox events continue) |
| `{"type":"ping"}` | all | server answers `{"type":"pong"}` |

Server → client:

| Frame | Meaning |
|---|---|
| `{"type":"ready","role":"visitor"\|"staff","heartbeatSeconds":25,"maxLifetimeSeconds":270}` | after a valid `auth` |
| `{"type":"message","conversationId":"uuid","message":ChatMessage}` | a new message (visitor: own conversation; staff: the watched one) |
| `{"type":"conversation","conversation":VisitorConversation-without-messages \| StaffConversation}` | status, waiting or contact changed (visitor: own; staff: any, for the inbox list) |
| `{"type":"summary","waiting":3,"open":7}` | staff only, after any inbox change |
| `{"type":"pong"}` | reply to ping |
| `{"type":"error","code":"bad_frame"\|"rate_limited"\|"not_found","message":"…"}` | then usually a close |

Unknown `type`, invalid JSON, a frame before `auth` other than `auth`, or a second `auth` → close `4400`. More than 20 client frames in 10 seconds → close `4429`.

### 24.3 Lifetime, heartbeat, close codes

- The server sends a WebSocket **Ping** control frame every 25 s and closes the socket with `4000` when no Pong arrived for 60 s.
- Every socket is closed by the server with `4000` ("reconnect") after 270 s, before Vercel's 300 s function limit; the client then fetches a new ticket and reconnects with `resume`/`watch` and its last `seq` (no message is lost: delivery is by sequence, not by event).
- Close codes: `1000` normal (client), `4000` reconnect, `4400` bad frame, `4401` ticket invalid, `4403` not allowed, `4408` auth timeout, `4429` rate limited. Clients reconnect on `4000` immediately and on network loss with backoff 1 s, 2 s, 5 s, 10 s, 30 s (max), and on `4400/4401/4403` only after fetching a new ticket once; two consecutive failures → switch to polling for 5 minutes.
- **Polling fallback** (no socket, refused upgrade, `503 SOCKET_UNAVAILABLE` or repeated failure): the widget polls `GET /v1/chat/visitor/conversation?afterSeq=` through a server action every 5 s while the panel is open and the tab visible (every 30 s when hidden; stops when the panel closes); the admin inbox polls the summary every 15 s and the open conversation every 5 s. The UI shows which mode is active (`design-tokens.md` §8.5).

### 24.4 Fan-out across instances

- Writes call `SELECT pg_notify('chat_events', $1)` inside the message/conversation transaction. Payload (≤ 200 bytes, **ids only, never text or contacts**): `{"o":"<org uuid>","c":"<conversation uuid>","s":7,"k":"message"}` or `{"o":…,"c":…,"k":"conversation"}`.
- Each API instance runs **one** `sqlx::postgres::PgListener` on `chat_events`, started when its first socket authenticates and stopped 120 s after its last socket closes. It connects with `DATABASE_URL_UNPOOLED` (the Neon pooler cannot `LISTEN`), outside the request pool. Received payloads go into a `tokio::sync::broadcast` channel (capacity 1 024); each socket task filters by its identity and, for `message`, reads the rows `seq > last_sent` from the database (so authorization and content come from the database, never from the payload). A lagging receiver (`RecvError::Lagged`) closes its socket with `4000`; the client resumes by `seq`.
- Listener connection loss → retry with backoff (1 s … 30 s); while it is down, sockets receive nothing and clients notice through the 270 s reconnect at the latest (they also poll on reconnect). This is acceptable for the message volume of one storefront.

## 25. Reviews

### 25.1 Staff — **org**, O, A, M, S

**Review (staff view):** `{ "id", "reservationId", "bookingRef": "EB-…" | null, "property": { "id", "name", "kind" }, "guestName": "Ama Mensah", "displayName": "Ama", "overall": 5, "ratings": { "cleanliness": 5, "accuracy": 4, "communication": 5, "location": 4, "value": 5 }, "comment": "…", "status": "published" | "hidden", "hiddenReason": null, "hiddenBy": { "userId", "name" } | null, "hiddenAt": null, "stayMonth": "2026-11", "submittedAt": "…" }`.

**ReviewRequest:** `{ "id", "kind": "auto" | "manual", "requestedBy": { "userId", "name" } | null, "emailStatus": NotificationStatus | null, "smsStatus": NotificationStatus | null, "expiresAt", "usedAt": null, "createdAt" }` — never the token or its hash.

| Method | Path | Body / query → Response |
|---|---|---|
| GET | `/v1/reviews` **paged** | `?propertyId&status=published\|hidden\|all&rating=1..5` → `{ data: Review[], nextCursor }` sorted `submitted_at DESC, id` |
| GET | `/v1/reviews/summary` | → `{ data: [ { "propertyId", "name", "kind", "published": true, "count": 12, "average": 4.7, "categories": { … }, "badge": "guest_choice" \| "second_favourite" \| "third_favourite" \| null } ] }` (every non-archived property, badge per `data-model.md` §10.4.9) |
| POST | `/v1/reviews/{id}/hide` | `{ "reason": string(3..500) }` → `Review`; hidden already → `422 invalid_transition` |
| POST | `/v1/reviews/{id}/unhide` | `{}` → `Review`; published already → `422 invalid_transition` |
| GET | `/v1/reservations/{id}/review` | → `{ "review": Review \| null, "requests": ReviewRequest[], "eligible": bool, "contacts": { "email": bool, "sms": bool } }` (route registered by `features/reviews`) |
| POST | `/v1/reservations/{id}/review-requests` | `{ "channels"?: ["email","sms"] }` (default both; unusable channels are skipped) → `201 { "request": ReviewRequest }` after sending. Errors: `422 review_not_open` (status not `checked_in`/`checked_out`), `422 already_reviewed`, `422 no_contact`, `429` (3 per reservation per 24 h) |

Audit `review.request` (actor staff, `changes.after = { channels, emailStatus, smsStatus }`), `review.hide`, `review.unhide`.

### 25.2 Review link — public, no auth (called by `apps/web` server code only)

The token travels **only in the request body**, never in an API path or query (so it never reaches API request logs). The website page `/reviews/<token>` is the one place a token appears in a URL (the emailed link, AGENTS.md §7 carve-out); that page sends `Referrer-Policy: no-referrer` and the analytics path rules reduce it to `/reviews`.

| Method | Path | Body → Response | Cache |
|---|---|---|---|
| POST | `/v1/public/reviews/lookup` | `{ "token": string(43, ^[A-Za-z0-9_-]{43}$) }` → `200 { "status": "open" \| "used" \| "expired" \| "reviewed", "property": { "title", "kind", "coverPhoto": { "url", "caption" } \| null }, "stay": { "checkIn", "checkOut", "sameDay" }, "guestFirstName": "Ama", "expiresAt": "…" }`; unknown token → `404`; malformed token → `400` | `no-store` |
| POST | `/v1/public/reviews/submit` | `{ "token": string(43), "overall": 1..5, "ratings": { "cleanliness", "accuracy", "communication", "location", "value" each 1..5 }, "comment": string(0..2000), "displayName": string(1..40, no "@", no "://") }` → `201 { "received": true }`. Errors: `404`; `422 review_link_used`, `review_link_expired`, `already_reviewed`; `400` field errors | `no-store` |

`reviewed` = another request of the same reservation already produced the review. Both routes are `deny_unknown_fields`, bodies ≤ 8 KiB, and the handler never logs the body.

### 25.3 Public property additions (adds to §15)

- `PublicProperty` and `PublicPropertySummary` gain `"rating": { "average": 4.7, "count": 12 } | null` and `"badge": "guest_choice" | "second_favourite" | "third_favourite" | null`. On `PublicProperty` (detail only) a non-null `rating` also carries `"categories": { "cleanliness": 4.8, "accuracy": 4.6, "communication": 4.9, "location": 4.5, "value": 4.6 }` (one decimal each).
- `GET /v1/public/properties/{slug}/reviews?cursor&limit=1..20 (default 10)` → `{ "data": [ { "displayName": "Ama", "stayMonth": "2026-11", "overall": 5, "comment": "…" } ], "nextCursor": … }`, published only, newest first; `public, max-age=60`.
- `GET /v1/public/properties?sort=recommended` (new optional value; default stays `published_at ASC`): badge rank first (Guest choice, 2nd, 3rd), then the rest by `published_at`.

## 26. Scheduler — `GET /internal/cron/tick`

- Auth: `Authorization: Bearer <CRON_SECRET>` (§21.2). Method `GET` because the Vercel schedule is declared with `requestMethod: "GET"` (and the legacy Cron fallback sends `GET`), with that header (`providers.md` §9). Unset/short secret or mismatch → `401`, body not read.
- Runs the jobs of `data-model.md` §10.7 in this order: `chat.escalate`, `reviews.auto_requests`, `chat.visitor_followup`, `payments.abandon`, `payments.refund_reconcile`, then the daily purges; a job missing from the build is skipped silently.
- Response `200`:
```json
{ "startedAt": "…", "budgetMs": 10000, "deadlineHit": false,
  "jobs": [ { "job": "chat.escalate", "status": "ok" | "skipped" | "partial" | "error", "processed": 2, "durationMs": 140, "note": "lease held" | null } ] }
```
  A job error is reported in its row (`error`, generic `note`, details in logs without PII) and never fails the tick (still `200`), so Vercel does not retry the whole tick.
- Local trigger: `mise run cron:tick` (curl with the local `CRON_SECRET` default from `mise.toml`).
- `/health` adds `"cron": "configured" | "missing"` and `"webServiceToken": "configured" | "missing"` (presence and length only), and `"chatSocket": "configured" | "polling"` (whether `CHAT_SOCKET_URL` is set).

## 27. First-party analytics ingest — `POST /v1/web/analytics/page-views`

Called only by the web route `apps/web/app/api/visit/route.ts` (server-to-server, `X-Web-Service-Token`). No JWT, no org header; the org is the storefront.

Request (`deny_unknown_fields`, body ≤ 2 KiB): `{ "path": string(1..300), "referrer": string(0..500), "ip": string(2..64), "userAgent": string(0..400), "country": string(0..2), "gpc": bool }`.

Response: always `204` for a well-formed request, whether stored or dropped (bots, GPC, limits, unknown storefront), so the beacon learns nothing. `400` for a malformed body, `401` without the token. The handler never logs the body. Rules: `data-model.md` §10.9.

The web route (`POST /api/visit`, same origin, body `{ "path", "referrer" }` ≤ 1 KiB, `Content-Type: text/plain` or `application/json` so `navigator.sendBeacon` works) returns `204` always; it drops the request before forwarding when `Sec-GPC: 1` or `DNT: 1` is present or the user agent matches the bot list, adds `ip` (first entry of `x-forwarded-for`, else `x-real-ip`), `userAgent` and `country` (`x-vercel-ip-country`), and forwards with a 2 s timeout, ignoring failures.

## 28. Analytics reports — **org**, O, A, M (S, C, X → `403`)

Common query: `?from=YYYY-MM-DD&to=YYYY-MM-DD` (org-local days, half-open, `to - from` 1..=400, default the last 30 days ending today+1); `400` otherwise. Every report returns `"from"`, `"to"`, `"timezone": "Africa/Accra"`. Money per currency, never summed across currencies. All counts are integers; percentages one decimal.

| Method | Path | Response |
|---|---|---|
| GET | `/v1/analytics/traffic` | `{ "totals": { "visitors": 1204, "pageViews": 3911 }, "daily": [ { "date", "visitors", "pageViews" } ] (every day of the range, zeros included), "topPages": [ { "path", "pageViews", "visitors" } ] (20), "referrers": [ { "host": "google.com" \| null, "visitors" } ] (10; null = direct or unknown), "countries": [ { "countryCode": "GH" \| null, "visitors" } ] (10), "devices": [ { "device": "mobile" \| "tablet" \| "desktop", "visitors" } ] }` |
| GET | `/v1/analytics/properties` | `{ "data": [ { "propertyId", "name", "kind", "published", "views", "visitors", "bookingStarts", "requests", "confirmed", "paid", "conversionPercent" } ] }` sorted by `views` desc. `views`/`visitors` from `/homes/{slug}` events; `bookingStarts` = visitors of `/homes/{slug}/book`; `requests` = website reservations created in range; `confirmed` = those with `confirmed_at`; `paid` = those with `paid_at`; `conversionPercent` = requests ÷ visitors × 100 (0 when no visitors) |
| GET | `/v1/analytics/payments` | `{ "byCurrency": [ { "currency": "GHS", "successful": { "count", "amountMinor" }, "failed": { "count" }, "abandoned": { "count" }, "pending": { "count" }, "refunded": { "count", "amountMinor" }, "netMinor" } ], "daily": [ { "date", "currency", "paidMinor", "refundedMinor" } ] }`. Attempts by `created_at` in range: `successful` = status `paid`, `failed`, `abandoned`, `pending` = `initialized`; refunds by `processed_at` (`processed` only); `netMinor` = successful − refunded |
| GET | `/v1/analytics/operations` | `{ "funnel": { "propertyViews", "bookingStarts", "requests", "confirmed", "paid", "completed" }, "requestsBySource": [ { "source": "website" \| "manual" \| "ical", "count" } ], "occupancy": { "bookedNights", "availableNights", "percent" }, "revenue": [ { "currency", "paidMinor", "refundedMinor", "netMinor" } ], "reviews": { "submitted", "published", "hidden", "average": 4.6 \| null, "requestsSent" }, "chat": { "conversations", "visitorMessages", "staffMessages", "medianFirstReplyMinutes": 12 \| null, "escalations" } }`. Occupancy as §12 over the range (blocks excluded from available nights); `completed` = checked-out website stays whose check-out falls in range |

`/v1/analytics/payments` is unchanged by L14. The Finance report that replaces the Payments tab is §34.

## 29. Payments and recorded refunds — **org** (read-only)

Refunds are issued in the Paystack dashboard. The API never creates one; it records what Paystack reports (`data-model.md` §10.6, `providers.md` §10).

**Refund:** `{ "id", "amountMinor": 120000, "currency": "GHS", "status": "pending" | "processed" | "failed", "createdAt", "processedAt": null }`.

**PaymentAttempt (staff view):** `{ "reference": "PAY-…", "amountMinor", "currency", "mode": "test" | "live", "status": "initialized" | "paid" | "failed" | "abandoned", "createdAt", "paidAt": null }`.

| Method | Path | Roles | Body → Response |
|---|---|---|---|
| GET | `/v1/reservations/{id}/payments` | O, A, M, S | → `{ "attempts": PaymentAttempt[], "refunds": Refund[], "paidMinor": 285000 \| null, "refundedMinor": 0, "currency": "GHS" \| null }` (route registered by `features/payments`; `refundedMinor` = processed refunds) |

- Staff `Reservation` gains `"refundedMinor": 0` (processed refunds; `0` when none).
- The webhook `POST /v1/public/webhooks/paystack` additionally accepts `refund.pending`, `refund.processing`, `refund.processed`, `refund.failed` (`providers.md` §10). `charge.success` handling is unchanged. Any other event, or a refund event it cannot match to a paid attempt, is stored as `ignored` and acknowledged `200` (no retry storm).

## 30. Route table additions (L11)

```
GET    /v1/guests                              GET /v1/guests/{id}
POST   /v1/guests/{id}/restrictions            POST /v1/guests/{id}/restrictions/{restrictionId}/lift
POST   /v1/chat/visitor/session                GET /v1/chat/visitor/conversation
POST   /v1/chat/visitor/messages               POST /v1/chat/visitor/quick-replies/{botAnswerId}
POST   /v1/chat/visitor/contact                POST /v1/chat/visitor/read      POST /v1/chat/visitor/ticket
GET    /v1/chat/summary                        GET /v1/chat/conversations      GET /v1/chat/conversations/{id}
POST   /v1/chat/conversations/{id}/messages|close|reopen
POST   /v1/chat/ticket                         GET /v1/chat/socket (WebSocket upgrade)
GET|POST /v1/chat/bot-answers                  PATCH|DELETE /v1/chat/bot-answers/{id}
GET|POST /v1/chat/canned-replies               PATCH|DELETE /v1/chat/canned-replies/{id}
GET    /v1/reviews                             GET /v1/reviews/summary
POST   /v1/reviews/{id}/hide|unhide
GET    /v1/reservations/{id}/review            POST /v1/reservations/{id}/review-requests
POST   /v1/public/reviews/lookup               POST /v1/public/reviews/submit
GET    /v1/public/properties/{slug}/reviews
POST   /v1/web/analytics/page-views
GET    /v1/analytics/traffic|properties|payments|operations
GET    /v1/reservations/{id}/payments
GET    /internal/cron/tick
```

## 31. Experiences (adds to §16, §17, §22, §29)

An experience is a bookable extra (data-model §11). The website reads the public list, the guest selects from it while booking, and staff manage the catalogue and quote dynamic items after accepting a request.

### 31.1 Public list — no auth

`GET /v1/public/experiences` → `200`

```json
{ "data": [ { "id": "uuid", "title": "Airport pickup and drop-off", "summary": "A driver to meet you on arrival or take you to your flight.", "pricingMode": "fixed", "priceMinor": 25000, "currency": "GHS", "imageUrl": "/experiences/airport.webp" } ] }
```

Storefront org only, `active` rows, ordered by `position, title`. `priceMinor` is `null` for a dynamic item, `imageUrl` is `null` when no photograph is set. No org id, creator, timestamps or inactive rows. An unconfigured storefront returns `{ "data": [] }`.

### 31.2 Staff catalogue — `/v1/experiences`, O/A/M (S, C, X → `403`)

`GET /v1/experiences` → `200 { "data": [ … ] }`: every row of the org, active and inactive, with `id`, `title`, `summary`, `pricingMode`, `priceMinor`, `currency`, `imageUrl`, `position`, `active`, `createdAt`, `updatedAt`, sorted by `position, title`.

`POST /v1/experiences` → `201 { ... }` with body:

| field | rule |
|---|---|
| `title` | string, trimmed 3..120; unique per org case-insensitively (`409 experience_exists`) |
| `summary` | string, trimmed 3..300 |
| `pricingMode` | `fixed` or `dynamic` |
| `priceMinor` | integer > 0 **required** when `fixed`, **must be omitted or null** when `dynamic` (`400`) |
| `currency` | exactly three uppercase letters; defaults to the org's `defaultCurrency` when omitted |
| `imageUrl` | optional; `https://…` or a site-relative path starting `/` |
| `position` | optional integer 0..999, default 0 |
| `active` | optional boolean, default true |

`PATCH /v1/experiences/{id}` accepts any subset of those fields with the same rules; another org's id is `404`; switching mode requires the matching price field. Audit `experience.create` / `experience.update` with the changed fields (never an image body). There is no delete route: set `active: false`.

### 31.3 Booking request — extends `POST /v1/guest/bookings` (§16)

The request body gains an optional array, at most eight entries:

```json
"experiences": [ { "experienceId": "uuid", "note": "Please meet us at Terminal 3." } ]
```

`note` is optional, trimmed, ≤ 500 characters. No duplicate `experienceId`. An unknown, inactive or another org's experience, or one whose `currency` differs from the reservation's, is `422 experience_unavailable` `One of those experiences is not available for these dates.` (never says which or why; another org's id is not a `404`). A longer note or a ninth entry is `400`. The selection, notes and prices are copied in the booking transaction; fixed prices add to `totalMinor`, dynamic ones stay pending. The idempotency replay compares the same selection and notes.

The guest booking view (§16) adds:

```json
"experiences": [ { "id": "uuid", "title": "…", "pricingMode": "dynamic", "priceMinor": null, "currency": "GHS", "note": "…", "status": "pending" } ],
"experiencesPending": true
```

`status` is `fixed`, `pending`, `quoted` or `declined`; `priceMinor` is `null` for pending/declined. `totalMinor` includes fixed and quoted items only.

### 31.4 Quote or decline — `PATCH /v1/reservations/{id}/experiences/{addonId}`, O/A/M only

Body, exactly one of:

```json
{ "priceMinor": 45000 }
{ "decline": true }
```

- `404` for another org's stay or add-on; `403` for support/cleaner/maintenance; `422 experience_not_dynamic` for a `fixed` item; `422 invalid_transition` unless the stay is `confirmed`; `409 payment_started` when a payment attempt exists (any status except `failed`); `400` for `priceMinor` ≤ 0 or both/neither field.
- `priceMinor` must use the add-on's `currency`. Quoting sets `quoted`, the price, `quoted_at`/`quoted_by`, adds the price to `reservations.experiences_minor` and `total_minor` in one transaction; declining sets `declined`, `quoted_at`/`quoted_by` and changes no money. Both audit `reservation.experience_quote`.
- The staff reservation view (§17) adds the same `experiences` array plus `quotedBy`/`quotedAt` per item and `experiencesPending`.

### 31.5 Payment gate — extends `POST /v1/guest/bookings/{ref}/pay` (§29)

While any dynamic item is `pending`, the route returns `422 experiences_pending` with `We are confirming the price of your experiences.` before resolving the provider or writing an attempt. A declined item is ignored. Once every dynamic item is quoted or declined, payment starts for the updated `totalMinor`; a fixed-only booking is unchanged.

---

# Notifications (L13)

## 32. Notifications, routing, delivery tracking, in-app and push

Plan: `development-plan.md` §16. Providers: `providers.md` §11–§14. Data: `data-model.md` §12. Roles: `data-model.md` §12.5 (`S`, `C`, `X` → `403` on every settings, log and provider route below). All bodies `deny_unknown_fields`; secrets never returned, logged, audited or echoed.

### 32.1 Types

**NotificationSettings:**
```json
{ "emailProvider": "plunk" | "onesignal",
  "ghanaSmsProvider": "appstract_sms" | "onesignal",
  "fallbackEnabled": true,
  "internationalSms": { "enabled": false, "dailyCap": 100, "sentToday": 0, "countryPrefixes": ["+1", "+44", "…"] },
  "otp": { "viaOnesignal": false, "internationalEnabled": false },
  "pushEnabled": false,
  "routes": [ RouteStatus ],
  "updatedAt": "…" | null, "updatedBy": { "userId", "name" } | null }
```
**RouteStatus** (computed, one per route in this order: `email`, `otp_email`, `ghana_sms`, `otp_ghana_sms`, `international_sms`, `otp_international_sms`, `push`):
```json
{ "route": "ghana_sms", "primary": "appstract_sms" | "plunk" | "onesignal" | null, "fallback": "onesignal" | "appstract_sms" | "plunk" | null,
  "effective": "appstract_sms" | "plunk" | "onesignal" | "log" | "off", "problems": [ "onesignal_not_live" ] }
```
`problems` values (fixed set, in this order when several apply): `plunk_not_live`, `appstract_not_live`, `onesignal_not_live`, `onesignal_email_sender_missing`, `onesignal_sms_sender_missing`, `onesignal_ghana_unsupported` (Ghana route primary is OneSignal), `international_off`, `otp_via_onesignal_off`, `push_off`, `admin_app_missing`. `effective = "off"` when the route is switched off; `"log"` when no provider is live.

**ProviderSetting** (§18) gains, for `appstract_sms` and `onesignal` only, `"webhook": { "url": "https://api.ebaarhomes.com/v1/public/webhooks/appstract-sms", "secretSet": true, "lastReceivedAt": "…" | null, "lastResult": "processed" | "ignored" | "rejected" | null }` (`url` = the API's public origin + path; `lastReceivedAt`/`lastResult` from the newest `provider_events` row of that provider; `rejected` is never stored, so it is `null` in L13). OneSignal's `config` = `{ "appId", "adminAppId", "emailFromAddress", "emailFromName", "emailReplyTo", "smsFrom", "smsFromOtp" }` (each `null` when unset) and `secretLast4` ⊆ `{ "apiKey", "adminApiKey", "eventStreamToken" }`; AppStract's `secretLast4` may include `"webhookSecret"`.

**LogEntry** (§18 list item, extended): adds `"event": "booking.confirmed" | null`, `"route": "email" | "ghana_sms" | "international_sms" | "push" | null`, `"deliveredVia": "email" | "sms" | "rcs" | "push" | null`, `"attemptCount": 1`, `"finalAt": "…" | null`; `channel` may be `push`; `provider` may be `onesignal`; `status` may be any `NotificationStatus` (`queued, sent, delivered, undelivered, failed, expired, bounced, suppressed, logged, skipped`).

**LogDetail:** LogEntry plus
```json
"attempts": [ { "seq": 1, "provider": "appstract_sms", "status": "delivered", "providerMessageId": "msg_…", "deliveredVia": "sms",
                "errorCode": null, "error": null, "segments": 1, "encoding": "GSM-7", "cost": { "amountMinor": 4, "currency": "GHS" } | null,
                "refunded": false, "test": false, "createdAt": "…", "sentAt": "…" | null, "deliveredAt": "…" | null, "finalAt": "…" | null,
                "events": [ { "source": "send" | "webhook" | "reconcile", "status": "queued", "errorCode": null, "occurredAt": "…", "applied": true } ] } ]
```
**InAppNotification:** `{ "id", "event": "booking.confirmed", "title", "body", "linkPath": "/bookings/EB-7K3Q9P" | null, "createdAt", "readAt": null }`.

**Preferences:**
```json
{ "audience": "guest" | "staff",
  "topics": [ { "topic": "bookings", "channels": { "email": { "enabled": true, "locked": true }, "sms": { "enabled": true, "locked": false }, "push": { "enabled": true, "locked": false } } } ] }
```
Topics listed: guest `bookings, payments, reviews, chat`; staff: O `bookings, payments, reviews, chat, account`; A, M `bookings, payments, reviews, chat`; S `bookings, reviews, chat`; C, X none (`topics: []`). Channels per topic (from the event table of `development-plan.md` §16.3; a channel not listed has no key): guest `bookings` {email (locked), sms, push}, `payments` {push}, `reviews` {email, sms, push}, `chat` {push}; staff `bookings` {email, push}, `payments` {push}, `reviews` {push}, `chat` {email, sms, push}, `account` {push}. Locked: guest `bookings.email` only (in-app is always on and not listed; codes and invitations are not preference-controlled).

**PushSubscription:** `{ "id", "subscriptionId", "createdAt", "lastSeenAt" }`. **PushStatus:** `{ "available": bool, "appId": "uuid" | null, "active": 2 }` (`available` = push on, OneSignal live and that surface's app id + key set).

### 32.2 Integrations (amends §18)

- `GET /v1/integrations` returns four settings in this order: `plunk`, `appstract_sms`, `onesignal`, `paystack`. `{provider}` path values add `onesignal`.
- `PUT /v1/integrations/onesignal` (O): `{ "config": { "appId"?: uuid|null, "adminAppId"?: uuid|null, "emailFromAddress"?: email|null, "emailFromName"?: 1..100|null, "emailReplyTo"?: email|null, "smsFrom"?: sender|null, "smsFromOtp"?: sender|null }, "secrets"?: { "apiKey"?: 20..512 starting "os_v2_app_", "adminApiKey"?: same, "eventStreamToken"?: 32..200 `[A-Za-z0-9_-]` }, "enabled": bool }`. `sender` = `^MG[0-9a-f]{32}$` or E.164. Enabling needs `appId` (`400 fields.config.appId = "required"`) and `apiKey` (`422 secret_required`); `adminAppId` without `adminApiKey` → `422 secret_required`. Omitted secret keys are kept; `null` in `secrets` is invalid (`400`).
- `PUT /v1/integrations/appstract_sms` accepts `secrets.webhookSecret` (`^whsec_[A-Za-z0-9_]{16,200}$`).
- `POST /v1/integrations/onesignal/test` (O): `{ "channel": "email", "to": email }` | `{ "channel": "sms", "to": E.164 }` | `{ "channel": "push" }` (to the caller's own active `admin` subscriptions; none → `422 no_push_subscription`). Sends the fixed test text (`Ebaar Homes test message. No action needed.`; email subject `Ebaar Homes test`) through OneSignal even when the routing switches point elsewhere, writes `notification_log.test = true` with one attempt, never falls back, 5 per hour per provider (`429`). Response as §18 plus `"logId": uuid | null`.
- `DELETE /v1/integrations/onesignal` wipes all three secrets (as §18).

### 32.3 Routing settings

| Method | Path | Roles | Body → Response |
|---|---|---|---|
| GET | `/v1/notifications/settings` | O, A, M | → `NotificationSettings` (a missing row reads as the defaults of `data-model.md` §12.2) |
| PUT | `/v1/notifications/settings` | O | `{ "emailProvider", "ghanaSmsProvider", "fallbackEnabled", "internationalSms": { "enabled", "dailyCap": 0..2000, "countryPrefixes": [ "^\+[1-9]\d{0,3}$" ] (0..100, unique, never "+233") }, "otp": { "viaOnesignal", "internationalEnabled" }, "pushEnabled" }` (every key required) → `NotificationSettings`. `otp.internationalEnabled` without `internationalSms.enabled` and `otp.viaOnesignal` → `422 international_otp_requires_switches`. Turning a switch on while its provider is not live is allowed (the route shows a problem). Audit `notification_settings.update` with `changes.before/after` of the changed fields |
| POST | `/v1/notifications/settings/preview` | O | `{ "to": email or E.164, "purpose": "message" | "otp" }` → `{ "route": "email" | "ghana_sms" | "international_sms", "attempts": [ { "provider": "onesignal", "sender": "MG…" | null } ], "blocked": null | "international_off" | "country_not_allowed" | "daily_cap" | "provider_off" | "otp_international_off" | "invalid_recipient", "note": string | null }`. Sends nothing, writes nothing. `note` for an international SMS: `OneSignal sends RCS when your sender has an approved RCS resource for this country, and SMS otherwise.` |

### 32.4 Delivery log (amends §18)

| Method | Path | Roles | Response |
|---|---|---|---|
| GET | `/v1/notifications/log?channel&status&template&reservationId&provider&event&route&from&to` **paged** | O, A, M | `{ data: LogEntry[], nextCursor }`; `provider` ∈ `plunk, appstract_sms, onesignal, log`; `from`/`to` = `YYYY-MM-DD` org-local, half-open, ≤ 400 days |
| GET | `/v1/notifications/log/{id}` | O, A, M | `LogDetail`; another org's row → `404` |
| GET | `/v1/notifications/stats?from&to` | O, A, M | `{ "from", "to", "timezone": "Africa/Accra", "byChannel": [ { "channel": "sms", "provider": "appstract_sms", "total", "delivered", "failed" (undelivered+failed+expired+bounced), "suppressed", "pending" (queued+sent), "skipped" (logged+skipped), "deliveredViaRcs", "deliveredViaSms", "cost": [ { "currency": "GHS", "amountMinor": 120 } ] } ] }` (by the log row's latest attempt; default the last 7 days) |

### 32.5 Provider webhooks — no auth header beyond the provider's own

| Method | Path | Auth | Contract |
|---|---|---|---|
| POST | `/v1/public/webhooks/appstract-sms` | `X-Signature` HMAC (`providers.md` §12.2) | `providers.md` §12. `200 {}` processed/duplicate/ignored; `400` malformed JSON after a valid signature; `401` bad/missing/stale signature or no stored secret; `413` body > 16 KiB; `5xx` database failure only |
| POST | `/v1/public/webhooks/onesignal` | `Authorization: Bearer <eventStreamToken>` | `providers.md` §11.6; same status codes |

Both resolve the storefront org server-side, ignore `X-Org-Id`, take no JWT, never log the body and are not rate-limited by the API (Vercel Firewall may be used by the orchestrator if abused).

### 32.6 In-app feeds

| Method | Path | Who | Body → Response |
|---|---|---|---|
| GET | `/v1/guest/notifications?unread=true\|false` **paged** (limit default 20) | guest token | own `audience = 'guest'` rows, `created_at DESC, id` → `{ data: InAppNotification[], nextCursor, unreadCount }` |
| POST | `/v1/guest/notifications/read` | guest token | `{ "ids": [uuid] (1..100) }` or `{ "all": true }` → `{ "unreadCount" }`; unknown or other users' ids are ignored (no error, no leak) |
| GET | `/v1/notifications/inbox?unread=` **paged** | **org**, any member | own `audience = 'staff'` rows → same shape |
| POST | `/v1/notifications/inbox/read` | **org**, any member | as the guest route |

### 32.7 Preferences

| Method | Path | Who | Body → Response |
|---|---|---|---|
| GET | `/v1/guest/notification-preferences` | guest token | `Preferences` (`audience: "guest"`) |
| PUT | `/v1/guest/notification-preferences` | guest token | `{ "changes": [ { "topic", "channel": "email" \| "sms" \| "push", "enabled": bool } ] (1..30) }` → `Preferences`. A locked pair → `422 preference_locked`; a topic or channel not listed for the caller → `400` |
| GET / PUT | `/v1/notifications/preferences` | **org**, any member | same, `audience: "staff"`, topics by role (§32.1) |

### 32.8 Push subscriptions and push config

| Method | Path | Who | Body → Response |
|---|---|---|---|
| GET | `/v1/guest/push` | guest token | `{ "status": PushStatus (surface web), "subscriptions": PushSubscription[] }` |
| POST | `/v1/guest/push-subscriptions` | guest token | `{ "subscriptionId": uuid }` → `201 PushSubscription`. Upsert on `(web, subscriptionId)`: an existing row of another user moves to the caller (`user_id` replaced, `revoked_at` cleared, `last_seen_at = now()`); more than 10 active for the caller → the oldest is revoked. `PushStatus.available = false` → `422 push_unavailable` |
| DELETE | `/v1/guest/push-subscriptions/{subscriptionId}` | guest token | `204`; sets `revoked_at`; not the caller's → `404` |
| GET | `/v1/notifications/push` | **org**, any member | as the guest route for surface `admin` (uses `adminAppId`) |
| POST / DELETE | `/v1/notifications/push-subscriptions[/{subscriptionId}]` | **org**, any member | as the guest routes, surface `admin` |

### 32.9 `/internal/otp` (amends §19.1)

- `channel: "sms"`: `to` must be E.164. A Ghana mobile is accepted as before. Any other number is accepted only when `providers.md` §13.2 rule 3 allows a code (`international_sms_enabled`, `otp_via_onesignal`, `international_otp_enabled`, prefix allowed, OneSignal live with a sender); otherwise `400 details.fields.to = "sms_country_unsupported"` (same answer for every reason, so the route reveals no settings).
- Provider by `providers.md` §13.2; fallback by §13.3; each try is an attempt row; the response `status` is the final attempt's.
- Caps of `providers.md` §13.4 add to the existing ones; the existing per-recipient limits apply to every country.
- `503 PROVIDER_NOT_CONFIGURED` when no allowed provider is live outside development (unchanged meaning).

### 32.10 Capabilities (amends §15)

`GET /v1/public/capabilities` → `{ "emailCodes": bool, "smsCodes": bool, "smsCodeCountries": ["+233", …], "bookings": bool, "push": { "appId": "uuid" } | null }`. `emailCodes` = some allowed email-code provider is live (or development). `smsCodes` = some allowed Ghana-code provider is live (or development). `smsCodeCountries` = `["+233"]` when `smsCodes`, plus the `sms_country_prefixes` when international codes are fully enabled (§32.9), else `[]`. `push` = the website App ID when push is available for surface `web`, else `null`. Cache header unchanged (`public, max-age=30`).

### 32.11 Scheduler (amends §26)

Jobs run after `analytics.purge` in this order: `notifications.reconcile`, `notifications.purge` (`data-model.md` §12.4).

### 32.12 Route table additions (L13)

```
GET    /v1/notifications/settings              PUT /v1/notifications/settings
POST   /v1/notifications/settings/preview
GET    /v1/notifications/log/{id}              GET /v1/notifications/stats
POST   /v1/public/webhooks/appstract-sms       POST /v1/public/webhooks/onesignal
GET    /v1/guest/notifications                 POST /v1/guest/notifications/read
GET    /v1/notifications/inbox                 POST /v1/notifications/inbox/read
GET|PUT /v1/guest/notification-preferences     GET|PUT /v1/notifications/preferences
GET    /v1/guest/push                          POST /v1/guest/push-subscriptions        DELETE /v1/guest/push-subscriptions/{subscriptionId}
GET    /v1/notifications/push                  POST /v1/notifications/push-subscriptions DELETE /v1/notifications/push-subscriptions/{subscriptionId}
(changed) GET /v1/integrations · PUT|DELETE /v1/integrations/onesignal · POST /v1/integrations/onesignal/test · GET /v1/notifications/log · GET /v1/public/capabilities · POST /internal/otp
```

## 33. Expenses — **org**, O, A, M (S, C, X → `403`)

Bills and repairs recorded against a property. Rules, groups and authorization: `data-model.md` §13. Money in minor units per currency; no total spans currencies. Error envelope, null and `PATCH` rules as §0.

| Method | Path | Body or query | Response |
|---|---|---|---|
| GET | `/v1/expenses` | `?from&to` (as §28; both optional, `to - from` 1..=400 when both are given), `propertyId`, `category`, `group` (`bill` \| `repair` \| `supply` \| `other`), `cursor`, `limit` (1..=100, default 50) | `{ "data": [ Expense ], "nextCursor": string \| null }` sorted `spent_on DESC, id` |
| GET | `/v1/expenses/summary` | `?from&to` (as §28) | `{ "from", "to", "byCurrency": [ { "currency", "totalMinor", "byGroup": { "bill", "repair", "supply", "other" }, "byCategory": [ { "category", "group", "totalMinor" } ], "byProperty": [ { "propertyId", "propertyName", "totalMinor" } ] } ] }`; a currency appears when it has expenses in range |
| POST | `/v1/expenses` | `{ propertyId, category, spentOn: "YYYY-MM-DD", amountMinor, currency, payee: { name, kind: "vendor" \| "person" }, description?, reference?, period?: { start, end } \| null, maintenanceTicketId? }` | `201` Expense; audit `expense.create` |
| GET | `/v1/expenses/{id}` | — | Expense |
| PATCH | `/v1/expenses/{id}` | partial of POST; omitted keys unchanged; `null` clears `period`, `maintenanceTicketId`, `description` and `reference` | Expense; the rules of `data-model.md` §13.1 apply to the stored result; audit `expense.update` |
| DELETE | `/v1/expenses/{id}` | — (O, A only; M → `403`) | `204`; audit `expense.delete` |

Expense JSON (camelCase), one object:

```
{ "id", "propertyId", "propertyName", "category", "group": "bill" | "repair" | "supply" | "other", "spentOn": "YYYY-MM-DD",
  "amountMinor", "currency", "payee": { "name", "kind": "vendor" | "person" }, "description", "reference",
  "period": { "start", "end" } | null, "maintenanceTicketId": uuid | null, "createdAt", "updatedAt" }
```

Never a vault, secret or other user's data.

Errors: `400` for shape and range (a lowercase currency, `amountMinor` 0, a payee name over 120 characters, a period over 366 days); `403` for S, C, X (and M on DELETE); `404` for another org's or unknown property, expense or ticket; `422 BUSINESS_RULE` with `details.rule`: `billing_period_required` (a bill without a period) or `ticket_property_mismatch` (the ticket belongs to another property of the same org).

## 34. Finance report — `GET /v1/analytics/finance` — **org**, O, A, M (S, C, X → `403`)

Same range rules as §28 (`from`, `to`, default the last 30 days ending today+1, `400` otherwise; `timezone` `Africa/Accra`). Definitions and dates: `data-model.md` §13.6. Money per currency; no total spans currencies. Payment counts and refund amounts equal `/v1/analytics/payments` (§28) for the same range. Replaces the Payments tab in the admin (`?tab=payments` maps to `finance`).

```
{ "from", "to", "timezone": "Africa/Accra",
  "byCurrency": [ { "currency": "GHS",
      "collectedMinor", "refundedMinor", "netRevenueMinor",
      "expensesMinor", "expensesByGroup": { "bill", "repair", "supply", "other" },
      "netAfterCostsMinor",
      "lossesMinor": { "refunds" }, "cancelledAfterPayment": { "count", "paidMinor", "keptMinor" },
      "missedMinor", "outstandingMinor",
      "payments": { "successful", "failed", "abandoned", "pending", "successRatePercent" },
      "averageBookingMinor" } ],
  "daily": [ { "date", "currency", "collectedMinor", "refundedMinor", "expensesMinor" } ],
  "byProperty": [ { "propertyId", "propertyName", "currency", "collectedMinor", "refundedMinor", "expensesMinor", "netAfterCostsMinor" } ],
  "byCategory": [ { "category", "group", "currency", "expensesMinor" } ] }
```

- `byCurrency` lists a currency when it has any attempt, refund, expense or reservation in range, sorted by code; `expensesByGroup` always has all four keys (zeros included).
- `payments` are counts; `successRatePercent` is one decimal or `null`; `averageBookingMinor` is `null` when there is no successful payment.
- `daily` has every day of the range for each listed currency (zeros included). `byProperty` is sorted by `propertyName`; `byCategory` lists each category with a row in range.
- Errors: `400` as §28; `403` for S, C, X. Nothing else.

## 35. Route table additions (L14)

```
GET    /v1/expenses                            POST /v1/expenses
GET    /v1/expenses/summary
GET    /v1/expenses/{id}                       PATCH /v1/expenses/{id}      DELETE /v1/expenses/{id}
GET    /v1/analytics/finance
```
