# Provider Contracts — Ebaar Homes

**Plunk (email) · AppStract SMS (SMS) · Paystack (payments)**

**Status:** added for the Ebaar Homes pivot (lane L10, `development-plan.md` §13); §8–§10 added for guest engagement (lane L11, `development-plan.md` §14); §11–§14 added for notifications (lane L13, `development-plan.md` §16), which win over §1–§10 where they differ. Adapted from the full-circle reference integration (`~/batcave/full-circle`: `backend/crates/connectors/src/{plunk,appstract_sms}.rs`, `backend/crates/fullcircle/src/features/{integrations,notifications}/`). Where this file and full-circle differ, this file wins. Paystack is used for booking payments (§8); Didit is not used.

All provider calls are server-side, from the Rust API only. No provider secret ever reaches `apps/web`, `apps/admin` or a browser. Each adapter lives in the new crate `backend/crates/connectors` (`superhost-connectors`) and speaks only the vendor's wire format. The `superhost` crate depends on it; the adapters never depend on `superhost`.

---

## 0. Credential management

Provider credentials are **admin-managed**, not environment variables.

- Stored in `app.provider_settings` (`data-model.md` §9.3): one row per `(org_id, provider)` for the storefront org. The secret map (`{"apiKey": "…"}`, or Paystack's `{"testApiKey": "…", "liveApiKey": "…"}`) is encrypted at rest with **AES-256-GCM** (`aes-gcm =0.10.3`): random 12-byte nonce per write, AAD = `provider_settings|<org_id>|<provider>`, `key_version` stored for rotation.
- The master key is `APP_ENCRYPTION_KEY` (32 random bytes, standard base64; read by the API at runtime and by the seed binary when it writes provider rows, see below). Missing or malformed key: the API boots, logs one error, every provider resolves to the **log sender** (§3), and `PUT /v1/integrations/{provider}` returns `500 INTERNAL_ERROR` with a generic message.
- The `seed` binary also needs **the same key** whenever it writes provider rows (local `seed` with `SEED_*` keys, production `seed --storefront-bootstrap`): it reads `APP_ENCRYPTION_KEY` from the operator's shell (in production the production value, pasted for that one command, never written to disk or history) and refuses to write provider rows without it. Key check: `crypto::key_check(key)` = lowercase hex of the 16-byte tag of AES-256-GCM over an empty plaintext with a 12-zero-byte nonce and AAD `superhost-key-check` (deterministic, reveals nothing usable about the key, no new crate). `GET /health` reports it as `encryptionKeyCheck`; the seed prints its own and, with `--expect-key-check <hex>` (copied from production `/health`), refuses to write on a mismatch. The flag is mandatory with `--storefront-bootstrap` when provider keys are given.
- The registry caches each provider for 5 minutes per API process and does not see writes made by the seed binary: after the bootstrap the operator waits 5 minutes (or redeploys the API) before checking `/v1/public/capabilities`.
- Owners write, test and disable (Admin → **Integrations**). Admins and managers read status only. Cleaners and maintenance get `403`.
- The API never returns a secret. Reads show `secretLast4` (per field), `status`, `config`, `lastTestedAt`, `lastTestError`.
- Every change writes one audit row (`integration.update|disable|test`) listing the changed **field names**, never values.
- The registry (`features/integrations/registry.rs`) decrypts in memory, caches each provider for 5 minutes, and drops the cache entry on every write through this API process.

Bootstrap-only environment (API): `APP_ENCRYPTION_KEY`, `INTERNAL_SERVICE_TOKEN` (see `development-plan.md` §13.6). No Plunk or AppStract secret belongs in any `.env*` file or Vercel env var. `seed` (local) and `seed --storefront-bootstrap` (production, orchestrator) may encrypt credentials read from the operator's shell (`SEED_PLUNK_API_KEY`, `SEED_APPSTRACT_API_KEY`) into `provider_settings`, so email codes work before the owner first signs in (`data-model.md` §9.7). They are optional, never committed, never stored in Vercel env, and absent by default.

---

## 1. Registry

| Capability | Provider (`app.provider` enum) | Adapter (crate `connectors`) | Used for |
|---|---|---|---|
| Email | `plunk` | `plunk::PlunkClient` | email one-time codes, booking emails, staff invitations |
| SMS | `appstract_sms` | `appstract_sms::AppstractSmsClient` | SMS one-time codes, booking confirmations |
| Payments | `paystack` | `paystack::PaystackClient` | booking checkout, verification and webhook |
| Email, SMS/RCS, web push *(L13, §11)* | `onesignal` | `onesignal::OneSignalClient` | email and SMS when the routing switches choose it (§13), all web push |

The domain depends on two traits defined in `features/notifications/` and never on a client type directly:

```rust
// Native async fn in traits (edition 2024); no async-trait crate. Static dispatch via generics.
pub trait EmailSender { async fn send(&self, to: &str, subject: &str, html: &str, text: &str) -> Result<SentMessage, SendError>; }
pub trait SmsSender   { async fn send(&self, to_e164: &str, from: &str, text: &str, reference: &str, idempotency_key: &str) -> Result<SentMessage, SendError>; }
```

`SentMessage { provider: Provider | Log, provider_message_id: Option<String>, status: NotificationStatus, test: bool }`. Each trait has three implementations: the real adapter, `LogSender` (§3) and `RecordingSender` (tests only).

---

## 2. Plunk (email)

Docs: <https://docs.useplunk.com>

### 2.1 Send

```http
POST https://next-api.useplunk.com/v1/send
Authorization: Bearer <Plunk secret (admin-managed)>
Content-Type: application/json
```

```json
{ "to": "guest@example.com", "subject": "Your Ebaar Homes code", "body": "<p>Your code is 102028.</p>", "from": "bookings@ebaarhomes.com", "name": "Ebaar Homes" }
```

Success: `{ "success": true, "data": { "contact": "cnt_…", "event": "evt_…", "timestamp": "…" } }` → `status = sent`, `provider_message_id = data.event` (or `data.contact` if no event).
Error: `{ "success": false, "error": { "code", "message", "statusCode", "requestId" } }` → `status = failed`, `error = "<code>: <message truncated to 200 chars>"` (no recipient, no body).

Client rules (copy full-circle `plunk.rs`): 15 s timeout; recipient validated before any call (one `@`, ≤254 chars, no whitespace); subject 1..200 chars; body 1..100 000 bytes; `Debug` never prints the secret; errors carry no body text.

### 2.2 Admin configuration

| Field | Stored as | Rule |
|---|---|---|
| API key (secret key) | encrypted secret `apiKey` | required to enable |
| From email | `config.fromEmail` | required; production value **`bookings@ebaarhomes.com`** (owner, 2026-11-27). The domain is on Vercel DNS; the orchestrator adds Plunk's DKIM/SPF records (EB-16) |
| From name | `config.fromName` | default `Ebaar Homes` |
| Reply-to | `config.replyTo` | optional |

Verify the sending domain's DKIM in Plunk before enabling production sends. Plunk delivery webhooks are **not** consumed in L10; the log records `sent` from the send response.

### 2.3 Email templates (`features/notifications/email.rs`)

Rendered in Rust from code (no Plunk templates), HTML + plain text, every variable HTML-escaped. Brand: Ebaar Homes wordmark as text, terracotta rule, ink text on paper. Subject prefix none.

| Template | Trigger | To | Variables |
|---|---|---|---|
| `otp_email` | `/internal/otp` channel `email` | the address | `code`, `minutes`, `purpose` (`sign-in` → "sign in", `email-verification` → "confirm your email", `password-reset` → "reset your password") |
| `booking_requested_guest` | guest creates a booking request | guest (real email only) | `ref`, `propertyName`, `checkIn`, `checkOut`, `nights`, `guestCount`, `total`, `holdHours`, `bookingUrl` |
| `booking_requested_staff` | same | every owner, admin, manager and (from L11) support member of the storefront org | `ref`, `propertyName`, dates, `guestName`, `guestCount`, `adminUrl` (`${ADMIN_URL}/reservations/<id>`) |
| `booking_confirmed` | staff confirm | guest | `ref`, `propertyName`, dates, `checkInTime`, `checkOutTime`, `addressLine1`, `city`, `bookingUrl`, `paymentNote` |
| `booking_declined` | staff decline | guest | `ref`, `propertyName`, dates, `reason` (staff text, ≤500, escaped), `homesUrl` |
| `booking_cancelled` | guest cancels, or staff cancel a website booking | guest + owners, admins, managers and (from L11) support | `ref`, `propertyName`, dates, `cancelledBy` |
| `staff_invitation` | `POST /v1/org/invitations` creates a pending invitation | invitee | `orgName`, `role`, `signUpUrl` (`${ADMIN_URL}/sign-up?email=<encoded>`) |

Never in any email: door code, wifi password, internal notes, another guest's data, a JWT or any token.

---

## 3. Log sender

Used when the provider row is missing, `status <> 'active'`, the secret cannot be decrypted, or `APP_ENCRYPTION_KEY` is absent.

| `APP_ENV` | Behaviour |
|---|---|
| `development` | Writes `notification_log` with `provider = 'log'`, `status = 'logged'`; prints one `tracing::info!` line with template and masked recipient. For `otp_*` templates only, also prints the code on one line prefixed `[development only]`. Returns success. |
| `preview` / `production` | Writes `notification_log` with `provider = 'log'`, `status = 'skipped'`, never prints a code or body. For `otp_*` templates the caller gets `503 PROVIDER_NOT_CONFIGURED` (codes must not silently vanish). Booking and invitation emails return success to the caller (the booking still succeeds; the admin log shows `skipped`). |

`GET /v1/public/capabilities` (`api.md` §15.5) tells the web app which code channels are live, so it never offers a channel that would hit the log sender in production.

---

## 4. AppStract SMS (SMS)

Docs: <https://docs.appstractone.com/docs>

Ghana only: MTN, Telecel, AT and Glo numbers. Prepaid wallet in cedis. An **approved sender ID** is required before live SMS (approval can take days; request it before EB-16). Test keys return `"test": true` and do not deliver.

### 4.1 Send a message

```http
POST https://api.appstractone.com/v1/messages
Authorization: Bearer <AppStract secret (admin-managed)>
Content-Type: application/json
Idempotency-Key: <key>
```

```json
{ "to": "+233241234567", "from": "EbaarHomes", "text": "Your Ebaar Homes code is 102028. It expires in 5 minutes.", "reference": "otp-3f2a9c" }
```

Response `202`: `{ "id": "msg_…", "to": "+233241234567", "status": "queued", "encoding": "GSM-7", "segments": 1, "cost": { "amount": "0.04", "currency": "GHS" }, "reference": "otp-3f2a9c", "test": false }` → `status = queued`, `provider_message_id = id`. `202` means accepted, not delivered.

Client rules (copy full-circle `appstract_sms.rs`): 15 s timeout; `normalise_mobile_number` accepts `0XXXXXXXXX`, `233XXXXXXXXX`, `+233XXXXXXXXX` (9 digits after the country code, leading `2`, `5`) and returns E.164 `+233…`; anything else → `SmsError::Invalid` before any call (the web UI says "SMS codes work for Ghana mobile numbers. Use email instead."). Sender ID 1..11 alphanumeric chars; text 1..480 chars; reference 1..100 chars; `Idempotency-Key` on every send.

**OTP:** Better Auth generates and verifies the code (§5). The AppStract `/v1/otp/send|verify` endpoints are **not** used; the code goes out as a normal message with template `otp_sms`.

### 4.2 Idempotency key

`md5(<to> || ':' || <template> || ':' || <reference or code> || ':' || to_char(now() at time zone 'UTC','YYYYMMDDHH24MI'))`, computed in SQL (`SELECT md5(...)`, as full-circle `otp.rs`) so no hash crate is added. A retry within the same minute is one SMS; a deliberate resend a minute later is a new one.

### 4.3 Admin configuration

| Field | Stored as | Rule |
|---|---|---|
| API key | encrypted secret `apiKey` | required to enable |
| Sender ID | `config.senderId` | required to enable; production value **`EbaarHomes`** (owner, 2026-11-27; exact case, 10 chars; sent as-is, never upper-cased), approved by AppStract; fallback when absent in development only: `EbaarHomes` |

~~Delivery webhooks (`/v1/webhooks/appstract-sms`, HMAC-SHA256) are **not** built in L10 (no `hmac`/`sha2` crates added). The log keeps the `queued` status from the send response.~~ **Superseded by §12 (L13):** the webhook is `POST /v1/public/webhooks/appstract-sms`, signed with the endpoint's `whsec_` secret (stored as AppStract secret `webhookSecret`); `hmac`/`sha2` are already workspace crates.

| Webhook signing secret *(L13)* | encrypted secret `webhookSecret` | optional; `whsec_` + 16..200 chars of `[A-Za-z0-9_]`; required for the webhook route to accept anything (§12) |

### 4.4 SMS templates (`features/notifications/sms.rs`)

GSM-7 only (no curly quotes, no em dash), ≤160 chars where possible.

| Template | Trigger | Text |
|---|---|---|
| `otp_sms` | `/internal/otp` channel `sms` | `Your Ebaar Homes code is {code}. It expires in {minutes} minutes. Do not share it.` |
| `booking_requested_sms` | booking request, guest has a verified phone **that is `+233`** (never `contactPhone`) | `Ebaar Homes: request {ref} for {propertyName}, {checkIn} to {checkOut}, received. We reply within {holdHours} hours.` |
| `booking_confirmed_sms` | staff confirm, guest has a verified phone **that is `+233`** (never `contactPhone`) | `Ebaar Homes: booking {ref} is confirmed. Pay from {shortUrl} to secure {propertyName}, check-in {checkIn} from {checkInTime}.` |
| `booking_declined_sms` | staff decline, guest has a verified phone **that is `+233`** (never `contactPhone`) | `Ebaar Homes: we could not confirm request {ref}. Details by email or at {shortUrl}` |
| `staff_invitation_sms` | `POST /v1/org/invitations` with a `+233` phone | `{orgName}: you are invited to join the team as {role}. Sign in at {adminUrl}/sign-in with this number.` |

`{shortUrl}` = `${WEB_URL}/bookings/{ref}`.

---

## 5. One-time codes (Better Auth → internal route)

Better Auth runs once: the handler at `https://app.ebaarhomes.com/api/auth` serves guests and staff, with the cookie on `.ebaarhomes.com` (`development-plan.md` §13.3). It **generates, stores and verifies** codes (6 digits, 5 minutes, 3 attempts). It only asks Rust to deliver them:

```
Better Auth plugin callback (sendVerificationOTP / sendOTP / sendPasswordResetOTP)
  → @superhost/auth sendOneTimeCode({ channel, to, code, purpose })     (server-only)
  → POST ${SUPERHOST_API_URL}/internal/otp   Authorization: Bearer ${INTERNAL_SERVICE_TOKEN}
  → Rust notifications::otp::deliver → Plunk (email) | AppStract (sms) | log sender
```

Contract of the route: `api.md` §19.1. Rules:

- The code is validated as 4..8 ASCII digits and never logged, stored, audited or returned (except the development log line, §3).
- Each send writes one `notification_log` row: template, **masked** recipient (`g***@example.com`, `+23324*****67`), status, provider id. No code, no body.
- Rate limits are enforced twice: Better Auth `rateLimit` per IP and path (`development-plan.md` §13.4) and Rust per recipient (`api.md` §19.1).
- `sendOneTimeCode` refuses non-https API URLs outside development and prints the code to the server console only when `APP_ENV=development` (as full-circle `one-time-code.ts`).

---

## 6. Notification log

Every email or SMS attempt writes one `app.notification_log` row (`data-model.md` §9.3), in its own short transaction after the business transaction has committed. A failed send never rolls back a booking or an invitation.

| Field | Value |
|---|---|
| `channel` | `email` \| `sms` |
| `provider` | `plunk` \| `appstract_sms` \| `log` |
| `template` | template name from §2.3 / §4.4 |
| `recipient_masked` | masked address or number |
| `reservation_id`, `user_id` | when known |
| `status` | `queued` \| `sent` \| `failed` \| `logged` \| `skipped` |
| `provider_message_id` | provider id or null |
| `error` | provider error code + truncated message, no PII |
| `test` | AppStract test key or Plunk test action |

Staff read it in Admin → Integrations → Activity (`GET /v1/notifications/log`, owners and managers).

**From L13** the row also carries `event`, `route`, `delivered_via`, `attempt_count`, `final_at`, provider `onesignal`, channel `push`, and the statuses `delivered`, `undelivered`, `expired`, `bounced`, `suppressed`; each provider try is a `notification_attempts` row and each status input a `notification_status_events` row (`data-model.md` §12). The log row is written **before** the first send (status `queued`, as `/internal/otp` already does) so that a webhook can never arrive for an unknown message.

---

## 7. Paystack (payments)

Paystack charges the guest after staff confirm a website request. The adapter is `paystack::PaystackClient`; it follows the full-circle reference (`backend/crates/connectors/src/paystack.rs`) and never sees card details.

### 7.1 Credentials and environment

| Field | Stored as | Rule |
|---|---|---|
| Test secret key | encrypted secret `testApiKey` | `sk_test_…`. One key per mode; save it even when the account is still under review. Test mode never moves real money. |
| Live secret key | encrypted secret `liveApiKey` | `sk_live_…`. Only usable after Paystack issues the live key; live mode takes real charges. |
| Mode | non-secret config `mode` | `test` or `live`; defaults to `test`. The selected mode's key must be stored before payments can be enabled. |

Admin → Integrations → **Payments** has **Test mode** and **Live mode** tabs. Each tab holds its key; saving the form activates the selected tab's mode. The test button calls `GET /balance` with the key for the saved mode; it sends no message and writes no `notification_log` row. The webhook URL to set in the Paystack dashboard is `${API_URL}/v1/public/webhooks/paystack`; test and live accounts each need it set. Payment attempts record the mode they were created in, so switching modes never reuses or settles the other mode's checkout.

### 7.2 API

- `POST https://api.paystack.co/transaction/initialize` with `{ reference, amount (minor units), currency, email, callback_url }`. The callback is `${WEB_URL}/bookings/{ref}/payment`.
- `GET /transaction/verify/{reference}`. A charge is settled only when Paystack reports `success` and the amount and currency match the attempt.
- Webhook `POST /v1/public/webhooks/paystack`: raw body, `x-paystack-signature` = lowercase hex HMAC-SHA512 under the stored secret key. A valid `charge.success` is claimed once in `app.provider_events` and settled once; a duplicate is acknowledged. Invalid signatures are `401`; processing failures are `5xx` so Paystack retries.
- No card number, CVV, authorization code or customer email is stored in `app.payment_attempts` or `app.provider_events`.
- Refund rules are policy pages; a refund is a Paystack action on the original transaction, not a new charge.

---

## 8. Guest engagement templates (L11)

Same rules as §2.3 and §4.4: rendered in Rust, every variable HTML-escaped in email, SMS GSM-7 only and ≤ 160 characters where possible (variables truncated with "..." to fit), SMS only to `+233` numbers, placeholder emails never mailed, one `notification_log` row per attempt, sent **after** the business transaction commits, a failed send never fails the action. New template names are added to `features/notifications/templates.rs`. Brand block, sign-off ("Ebaar Homes Limited") and footer are the existing email layout.

### 8.1 Email

| Template | Trigger | To | Subject | Body (plain-text form; the HTML form has the same sentences) |
|---|---|---|---|---|
| `review_request` | staff review request, or the automatic request 2 h after check-out (`data-model.md` §10.4) | the stay's guest email (§10.4.3) | `How was your stay at {propertyName}?` | `Hello {firstName},` / `Thank you for staying at {propertyName} ({stayDates}).` (`stayDates` = `12–15 Dec 2026`, or one date for a same-day space) / `Would you tell us how it went? It takes two minutes, and your review helps other guests choose.` / button and link **`Leave a review`** → `{reviewUrl}` / `The link works once and expires on {expiryDate}. You do not need to sign in.` |
| `chat_waiting_staff` | job `chat.escalate`, at most one digest per org per hour (`data-model.md` §10.5.10) | every O, A, M, S member with a verified real email | `{count} chat message(s) waiting for a reply` (`1 chat message waiting for a reply`, `3 chat messages waiting for a reply`) | `{count} conversation(s) on the Ebaar Homes website chat have waited more than an hour for a reply. The oldest has waited {oldestWait}.` (`2 hours 10 minutes`) / button **`Open the chat inbox`** → `{adminUrl}/chat` / `You get this because you can reply to website chats.` — **no visitor names, contacts or message text** |
| `chat_reply_visitor` | job `chat.visitor_followup` | the conversation's contact email, or the linked user's verified real email | `Ebaar Homes replied to your message` | `Hello {name},` / `We replied to your message on the Ebaar Homes website:` / the staff messages after the visitor's last read one, at most 3, each cut to 500 characters, each prefixed `{staffFirstName}:` / button **`Continue the conversation`** → `{webUrl}/?chat=open` / `If you did not write to us, you can ignore this email.` |

`{reviewUrl}` = `${WEB_URL}/reviews/{token}` (the one URL that carries a token, AGENTS.md §7). The token appears only in this email/SMS body and that web path, never in the log, audit, error text or an API path or query (`api.md` §25.2). `{firstName}` = first word of the reservation's `guest_name` (else "there").

### 8.2 SMS

| Template | Trigger | Text |
|---|---|---|
| `review_request_sms` | as `review_request`, when the guest's phone is `+233` | `Ebaar Homes: thank you for staying at {propertyName}. Tell us how it went: {reviewUrl}` (`propertyName` cut to 30 chars) |
| `chat_waiting_staff_sms` | as `chat_waiting_staff`, verified `+233` phone, only in the first 12 digests of the org in any 24 hours | `Ebaar Homes: {count} website chat(s) waiting over an hour. Reply at {adminUrl}/chat` |
| `chat_reply_visitor_sms` | job `chat.visitor_followup`, when the phone is a Ghana mobile, alongside the email when one is reachable (`data-model.md` §10.5.11) | `Ebaar Homes replied to your chat message. Open {webUrl}/?chat=open on the same device to read it.` |

The only SMS a chat visitor can receive is `chat_reply_visitor_sms`: no message text, no name, no link token.

### 8.3 Recipients and limits

- Review requests: at most one automatic request per reservation ever; manual requests 3 per reservation per 24 h (`api.md` §25.1).
- Chat digests (`data-model.md` §10.5.10): **at most one digest per org per hour**, and the SMS part in **at most 12 digests per org per 24 hours** (`chat_escalations.sms_sent`); after the cap the digest goes by email only and the job logs one `error` line. The SMS global cap of §19.1 does not apply (different template); these caps bound the worst case to 24 digest emails and 12 digest SMS per staff member per day, whatever an anonymous visitor does. A conversation that waits through the hourly gate is included in the next digest and only then marked notified.
- Sending functions (`features/notifications/service.rs`, the only place that sends): `send_review_request(ctx, …)` (GE-07; email + `+233` SMS, returns both statuses), `send_chat_waiting_digest(ctx, org_id, count, oldest_wait, sms: bool)` (GE-13), `send_chat_reply_visitor(ctx, …)` (GE-13); recipients from `notifications::repo::staff_recipients_with_phone(ex, org_id, roles)` (GE-13: user id, verified real email or `None`, verified `+233` phone or `None`). Chat and reviews call these service functions, never the notifications repo.
- Visitor follow-up: one email and/or one Ghana SMS per staff reply episode (both when both are reachable; each channel at most once; never retried), at most one episode per conversation per 6 hours; `chat_reply_visitor_sms` at most 1 per recipient hash per 24 h and 30 per org per 24 h (counted in `notification_log`, every status except `skipped`; over the cap → `skipped`, one `error` line with the org id only, and the email still goes out).
- Skip reasons (`error` of a `skipped` `chat_reply_visitor_sms` row): `sms.country` (not a Ghana mobile), `sms.web_url` (`WEB_URL` unset), `sms.hash` (the recipient hash failed), `sms.cap` (the per-number or org cap). A visitor send still running when the tick budget ends is logged `failed` with error `the send did not finish inside the tick budget` and counts toward the caps.
- Sending function: `send_chat_reply_visitor_sms(ctx, org_id, to)` (beside `send_chat_reply_visitor`).

## 9. Scheduler (Vercel Schedules)

- The Vercel team is on the **Pro** plan (recorded 2026-12-01 by the orchestrator), so a five-minute cadence is allowed. Vercel's documentation (checked 2026-12-01) calls `crons` the legacy Cron Jobs and points new work to **`schedules`**; a schedule with a **`path` target** sends an HTTP request to that route of the production deployment, which works for any framework, including `"framework": "container"` (the `function` target needs a Vercel Function file and does not apply to a container). Path schedules send `POST` unless `requestMethod` is set, and send `Authorization: Bearer <CRON_SECRET>` on every request when the project has `CRON_SECRET`. Default jitter is 1 minute, which is fine for one- and two-hour rules.
- `backend/vercel.json` becomes:
```json
{
  "framework": "container",
  "schedules": {
    "engagement-tick": { "schedule": "*/5 * * * *", "path": "/internal/cron/tick", "requestMethod": "GET" }
  }
}
```
- Never declare the same path in both `schedules` and `crons` (it would run twice per occurrence). The route contract is `api.md` §26; the jobs are `data-model.md` §10.7.
- Instances scale to zero; nothing relies on in-process timers. A missed tick only delays work by five minutes; every job is idempotent and bounded.
- **Verification (GE-24, orchestrator):** after deploy, the project's Schedules view lists `engagement-tick`; `app.job_leases` rows show `last_finished_at` within 10 minutes.
- **Fallbacks, in order**, if the schedule does not run for the container project: (1) replace the `schedules` key with the legacy `"crons": [ { "path": "/internal/cron/tick", "schedule": "*/5 * * * *" } ]` (Vercel Cron sends `GET` with the same `Authorization` header) and redeploy the API; (2) if neither runs, add the same schedule to the admin project with a route `apps/admin/app/api/cron/tick/route.ts` that checks `CRON_SECRET` and forwards the call server-to-server (a new small task, not in this plan's waves).
- Local: `mise run cron:tick` calls `http://localhost:8080/internal/cron/tick` with the local default secret.

## 10. Paystack refund webhook and refund lookups (adds to §7)

Refunds are issued in the Paystack dashboard; the API only records them (`data-model.md` §10.6). Nothing in L11 calls Paystack's create-refund endpoint.

- **Events handled:** `refund.pending`, `refund.processing`, `refund.processed`, `refund.failed`. The handler **never trusts the payload** beyond locating things: the transaction reference from `data.transaction_reference`, else `data.transaction.reference`, else `data.reference` (first non-empty string), and the refund id from `data.id` (integer, or a numeric string). Paystack's examples send `amount` as a string; any amount is parsed leniently (integer or numeric string) and used only for the fallback key below.
- **Event key** for `provider_events`: `refund:<event>:<data.id>` when the id is present, else `refund:<event>:<transaction reference>:<data.amount or 0>`. A repeated delivery of the same event is claimed once; a later state of the same refund (`refund.processed` after `refund.pending`) is a different key and is processed.
- **Processing:** find the paid `payment_attempts` row by the transaction reference (storefront org, same Paystack mode). No reference, or no matching paid attempt → `ignored`, `200`. Otherwise ask Paystack:
  - with a refund id: `fetch_refund(id)` = `GET /refund/{id}`;
  - without one: `list_refunds_page(from, page)` = `GET /refund?from=<attempt.created_at, ISO 8601>&perPage=100&page=n`, following pages until a page is empty (at most 10 pages), keeping **only** items whose transaction (`transaction_reference`, `transaction.reference`, or `transaction` id against `provider_transaction_id`) matches the attempt. The list's documented query parameters are only `perPage`, `page`, `from` and `to`; no reference filter is assumed.
  Each refund Paystack returns is recorded only if it matches the attempt by `data-model.md` §10.6 rule 2 (a fetched refund tied to another transaction is not stored and the event is `ignored`), then rules 3–4 apply.
- **Reconcile job** (`payments.refund_reconcile`): `GET /refund/{provider_refund_id}` for each due pending row, with the same match check; a mismatch is logged (`warn`, ids only) and the row is left unchanged.
- `charge.success` keeps its current envelope; the webhook parses `event` first and only then the event-specific `data` shape, so a refund payload without `data.reference` no longer fails parsing (today's envelope requires `data.id` and `data.reference` for every event).
- **Connector** (`connectors/src/paystack.rs`): the unverified `refund_status` lookup (it used an undocumented `?reference=` filter) is replaced by `fetch_refund(id) -> RefundRecord` and `list_refunds_page(from, page) -> Vec<RefundRecord>`; `RefundRecord { id, transaction_id: Option<i64>, transaction_reference: Option<String>, amount_minor, currency, status }` parsed leniently (transaction as an integer or an object with `id`/`reference`; amount integer or numeric string). `refund()` stays as it is and is not called. `TransactionStatus` gains `Abandoned`.
- Stored payload: the existing allow-list plus `transaction_reference`, refund `id`, `status`, `amount`, `currency`; never customer data or notes.

---

# Notifications (lane L13, `development-plan.md` §16)

## 11. OneSignal (email, SMS/RCS, web push)

Docs: <https://documentation.onesignal.com> (checked 2026-12-02; `development-plan.md` §16.1 F2–F10).

### 11.1 Credentials and configuration (Admin → Integrations → OneSignal; owner only)

| Field | Stored as | Rule |
|---|---|---|
| App ID (website) | `config.appId` | UUID; required to enable. The OneSignal app whose web origin is `https://ebaarhomes.com` (local: `http://localhost:3000`). Used for email, SMS/RCS and guest push. Public value (it is in the page SDK). |
| App API key (website app) | encrypted secret `apiKey` | required to enable; starts `os_v2_app_`, 20..512 chars; sent as `Authorization: Key <apiKey>` |
| Admin App ID | `config.adminAppId` | optional UUID; the second app with origin `https://app.ebaarhomes.com` (local `http://localhost:3001`). Without it staff push is hidden. |
| Admin App API key | encrypted secret `adminApiKey` | required when `adminAppId` is set (`422 secret_required`) |
| Email from address | `config.emailFromAddress` | required before email can route to OneSignal; default suggestion `bookings@ebaarhomes.com` (domain verified in OneSignal) |
| Email from name | `config.emailFromName` | default `Ebaar Homes`, ≤ 100 |
| Reply-to | `config.emailReplyTo` | optional email |
| SMS sender | `config.smsFrom` | required before SMS can route to OneSignal: a OneSignal Messaging Service id `^MG[0-9a-f]{32}$` or an E.164 number |
| SMS sender for codes | `config.smsFromOtp` | optional, same format; a dedicated OTP sender (F7). Codes use it when set, else `smsFrom` |
| Event Stream token | encrypted secret `eventStreamToken` | optional; 32..200 chars of `[A-Za-z0-9_-]`; generated in the browser by the admin page (`crypto.getRandomValues`, 32 bytes, base64url) and pasted by the owner into OneSignal's Event Stream header; the webhook refuses everything while it is unset |

Status, `secretLast4`, test and disable work as §0 and `api.md` §18. Nothing about OneSignal is an environment variable.

### 11.2 Client (`connectors/src/onesignal.rs`)

Base URL `https://api.onesignal.com` (tests point it at the stand-in). 15 s timeout, no redirects, `Content-Type: application/json`, `Authorization: Key <key>`. `Debug` never prints a key; errors carry no body text, no recipient. Every send carries `idempotency_key` = the attempt id (a uuid v4, `data-model.md` §12) and `name` = the template name (≤ 128). One recipient per request.

| Function | Request | Accepted when |
|---|---|---|
| `send_email(app_id, EmailSend { to, subject (1..200), html (1..100 000 bytes), from_name, from_address, reply_to, include_unsubscribed })` | `POST /notifications?c=email` `{ "app_id", "email_to": [to], "email_subject", "email_body": html, "email_from_name", "email_from_address", "email_reply_to_address"?, "include_unsubscribed", "disable_email_click_tracking": true, "idempotency_key", "name" }` | `200` with non-empty `id` |
| `send_sms(app_id, SmsSend { to_e164, text (1..1 600), sms_from })` | `POST /notifications?c=sms` `{ "app_id", "include_phone_numbers": [to_e164], "contents": { "en": text }, "sms_from", "idempotency_key", "name" }` (no `track_link`, no media) | same |
| `send_push(app_id, PushSend { subscription_ids (1..=20 uuids), heading (1..60), content (1..140), url (https) })` | `POST /notifications?c=push` `{ "app_id", "include_subscription_ids", "headings": { "en" }, "contents": { "en" }, "url", "idempotency_key", "name" }` | same |
| `view_message(app_id, id)` | `GET /notifications/{id}?app_id={app_id}` | `200`; parsed leniently into `MessageReport { sms: Option<SmsCounts { provider_successful, sms_delivered, rcs_delivered, failed, errored, provider_failed, provider_errored, provider_undelivered }> }`, every count optional (missing = 0) |

Answers map to `OneSignalError` kinds: `Invalid` (checked before any call), `NotSubscribed` (`200` with empty `id`: the recipient opted out or is unsubscribed), `BadRequest` (400), `Unauthorized` (401/403), `RateLimited` (429), `Server` (5xx), `Timeout`, `Network`. The first four plus `RateLimited` are **definite refusals** (§13.3); `Server`, `Timeout` and `Network` are **ambiguous**. Error text stored: `onesignal.<kind>` plus at most 200 chars of OneSignal's first `errors` string, with any `+digits` or `@` token replaced by `[redacted]`.

### 11.3 Email through OneSignal

Same templates as Plunk (§2.3, §8.1; HTML only, OneSignal has no text part). `include_unsubscribed: true` for one-time codes, the four guest booking emails, `booking_requested_staff`, `booking_cancelled` and `staff_invitation` (account messages, F8); `false` for `review_request`, `chat_reply_visitor`, `chat_waiting_staff`. Click tracking always off. Accepted → attempt `sent`.

### 11.4 SMS/RCS through OneSignal

Same texts as §4.4 and §8.2 (GSM-7). Accepted → attempt `queued`. OneSignal picks RCS or SMS (F2); the attempt's `delivered_via` is learnt from `view_message` (`rcs_delivered ≥ 1` → `rcs`, else `sms_delivered ≥ 1` → `sms`). `NotSubscribed` → attempt `suppressed`, error code `onesignal.not_subscribed`, **no fallback** (§13.3). Sender: `smsFromOtp` (codes, when set) else `smsFrom`.

### 11.5 Web push through OneSignal

- Two apps (F9): `web` surface → `appId`/`apiKey`; `admin` surface → `adminAppId`/`adminApiKey`.
- Browser side (`apps/web`, `apps/admin`): `public/OneSignalSDKWorker.js` contains exactly `importScripts("https://cdn.onesignal.com/sdks/web/v16/OneSignalSDK.sw.js");`. The page script `https://cdn.onesignal.com/sdks/web/v16/OneSignalSDK.page.js` is injected (`next/script`, `strategy="lazyOnload"`) only when the signed-in user opens the push switch or already has an active subscription on that surface (`push.active` from the API). Init: `OneSignal.init({ appId, requiresUserPrivacyConsent: true, autoResubscribe: true, notifyButton: { enable: false }, promptOptions: { slidedown: { prompts: [] } }, serviceWorkerPath: "OneSignalSDKWorker.js", allowLocalhostAsSecureOrigin: <APP_ENV is development> })`. On "Turn on": `OneSignal.setConsentGiven(true)`, `await OneSignal.Notifications.requestPermission()`, `await OneSignal.User.PushSubscription.optIn()`, read `OneSignal.User.PushSubscription.id` and send it to the server action (`api.md` §32.8). On "Turn off" and on sign-out (when the SDK is loaded): `OneSignal.User.PushSubscription.optOut()` and the revoke server action. Never `OneSignal.login`, `addAlias`, `addTag`, `addEmail`, `addSms` or slidedown prompts.
- Server side: one push per recipient user per event: all their active subscriptions on that surface (≤ 10) in `include_subscription_ids`. Accepted → attempt `sent`; a `200` with empty `id` → `failed` `onesignal.not_subscribed` and every listed subscription id is revoked.
- Text: §14.1 `title` as `headings`, `body` cut to 140 chars as `contents`, `url` = `${WEB_URL}` (web) or `${ADMIN_URL}` (admin) + the event's link path.

### 11.6 Event Stream → `POST /v1/public/webhooks/onesignal`

Owner setup in OneSignal (Data → Event streams → New): method `POST`; URL `https://api.ebaarhomes.com/v1/public/webhooks/onesignal`; header `Authorization: Bearer <eventStreamToken>`; events **SMS Delivered, SMS Undelivered, SMS Failed, Email Received, Email Bounced, Email Failed, Email Suppressed, Push Failed, Push Unsubscribed**; custom body exactly:

```json
{ "id": "{{ event.id }}", "kind": "{{ event.kind }}", "timestamp": "{{ event.timestamp }}", "messageId": "{{ message.id }}", "subscriptionId": "{{ event.subscription_id }}" }
```

Handling (`features/notifications/webhooks.rs`):
- Auth: `Authorization` must equal `Bearer <eventStreamToken>` of the storefront's OneSignal row (constant time); token unset, row missing or mismatch → `401`, body not parsed. Body ≤ 16 KiB, else `413`.
- Parse leniently (`timestamp` string or number: Unix seconds, or RFC 3339); missing `id` or `kind` → `400`.
- Claim `provider_events (provider 'onesignal', provider_event_id = id)` with payload `{ kind, messageId, timestamp }` (subscription ids are not stored there); a duplicate → `200`, nothing else.
- Kind map → attempt status: `message.sms.delivered` → `delivered`; `message.sms.undelivered` → `undelivered`; `message.sms.failed` → `failed`; `message.email.received` → `delivered`; `message.email.bounced` → `bounced`; `message.email.failed` → `failed`; `message.email.suppressed` → `suppressed`; `message.push.failed` → no status change, error code `push.failed` recorded in history; `message.push.unsubscribed` → revoke the push subscription with that `subscriptionId` (any user), history only. Any other kind → `ignored`.
- The attempt is found by `(provider 'onesignal', provider_message_id = messageId)` in the storefront org; none → event `ignored`, `200`.
- Responses: `200 {}` for every authenticated, well-formed event (processed, duplicate or ignored); `5xx` only for a database failure (OneSignal retries). Never logs the body.

## 12. AppStract delivery webhook → `POST /v1/public/webhooks/appstract-sms`

Docs: <https://docs.appstractone.com/docs/webhooks> (checked 2026-12-02; `development-plan.md` §16.1 F11). Supersedes the §4.3 deferral.

### 12.1 Registration (owner, once)

In the AppStract dashboard or with `POST https://api.appstractone.com/v1/webhooks` `{ "url": "https://api.ebaarhomes.com/v1/public/webhooks/appstract-sms", "events": ["message.sent","message.delivered","message.failed","balance.low","sender_id.updated"], "description": "Ebaar Homes delivery" }`. The response's `secret` (`whsec_…`, shown once) is pasted into Admin → Integrations → AppStract → Delivery webhook (secret `webhookSecret`). The product never calls the webhook-management endpoints itself.

### 12.2 Signature

`X-Signature: t=<unix seconds>,v1=<64 hex>`. Split on `,`, then on the first `=`; both parts required, `t` an integer, `v1` 64 lowercase hex. Expected = lowercase hex HMAC-SHA256 (crates `hmac` 0.13 + `sha2` 0.11) with key = the secret's UTF-8 bytes **including** the `whsec_` prefix, over `"<t>." + raw body bytes`. Compare in constant time (`Mac::verify_slice`). Reject when `|now − t| > 300`. Connector function: `appstract_sms::verify_webhook_signature(secret: &[u8], header: &str, raw_body: &[u8], now_unix: i64) -> bool` (unit-tested with a fixed vector computed in the test). Missing secret, missing/malformed header, mismatch or stale → `401`, body not parsed. Raw body ≤ 16 KiB, else `413`.

### 12.3 Envelope and claim

`{ "id": "evt_…", "type": "<event>", "createdAt": RFC 3339, "data": { … } }`. Claim `provider_events (provider 'appstract_sms', provider_event_id = id)`; duplicate → `200`. Stored payload allow-list: `type`, `createdAt`, `data.id`, `data.status`, `data.segments`, `data.errorCode`, `data.refunded`, `data.batchId`, and for `balance.low` `balance`, `threshold`, `currency`, for `sender_id.updated` `name`, `status`, `rejectionReason` (≤ 200 chars). **Never** `data.to`, `data.from`, `data.reference` or any text.

### 12.4 Mapping to the log

| Event (`data.status`) | Attempt change | Fields set |
|---|---|---|
| `message.sent` (`sent`) | `queued` → `sent` | `sent_at` = `createdAt` |
| `message.delivered` (`delivered`) | → `delivered` (final) | `delivered_at` = `createdAt`, `delivered_via = 'sms'`, `segments`, `refunded` |
| `message.failed` (`undelivered` / `failed` / `expired`) | → that status (final) | `error_code` = `appstract.<errorCode>` (`[a-z0-9_]` only, else `appstract.unknown`), `segments`, `refunded` |
| `balance.low` | none | in-app + push event `staff.sms_balance_low` to owners (§14.1), at most once per 6 hours per org |
| `sender_id.updated` | none | event `staff.sender_id_updated` to owners |
| `batch.completed`, anything else | none | `ignored` |

The attempt is found by `(provider 'appstract_sms', provider_message_id = data.id)` in the storefront org; none → `ignored`. Status order and the `expired → delivered` exception: `development-plan.md` §16.4. Every event (applied or not) adds a `notification_status_events` row with `source = 'webhook'`. Reply `200 {}` within the 10 s AppStract allows; `5xx` only on a database failure (AppStract retries for 24 h).

### 12.5 Cost and lookup

The send response's `segments`, `encoding` and `cost` (`"0.04"` GHS → `cost_minor = 4`, `cost_currency = 'GHS'`; parsed as a decimal string with at most 2 decimals, else left null) are stored on the attempt. The reconcile job (`data-model.md` §12.4) calls `GET /v1/messages/{id}` (`appstract_sms::get_message(id) -> MessageRecord { status, segments, cost, error_code, sent_at, delivered_at, test }`) for attempts without a final status.

Test fixture (used by NT-09 tests and the demo; secret `whsec_testsecret0000000000`): body `{"id":"evt_test_1","type":"message.delivered","createdAt":"2026-12-02T10:00:00Z","data":{"id":"msg_test_1","to":"+233241234567","from":"EbaarHomes","status":"delivered","segments":1,"reference":"otp-abc123","batchId":null,"errorCode":null,"refunded":false}}`; the test computes the header from that secret and the current time.

## 13. Provider routing (`features/notifications/routing.rs`, `dispatch.rs`)

### 13.1 Inputs

`notification_settings` (`data-model.md` §12.2), the registry's liveness of `plunk`, `appstract_sms`, `onesignal` (and OneSignal's `emailFromAddress`, `smsFrom` presence), the recipient (email or E.164), the purpose (`otp` or `message`) and today's international count. `routing::plan(settings, liveness, recipient, purpose, counts) -> Plan { route, attempts: Vec<Provider> (0..=2), blocked: Option<BlockReason> }` is a **pure function**; every row of `development-plan.md` §16.3 is a unit test.

### 13.2 Rules

1. **Email:** primary = `email_provider`; for `otp` with `otp_via_onesignal = false` the primary is `plunk` and there is no OneSignal step. A primary that is not live is skipped (attempt row `skipped`, error code `provider.off`) and the other provider is used when `fallback_enabled` and it is live (and allowed for `otp`). No live provider → log sender (§3): development `logged`, elsewhere `skipped` (and `503` for codes).
2. **Ghana mobile** (`^\+233[25]\d{8}$`): primary = `ghana_sms_provider`, except `otp` with `otp_via_onesignal = false` → `appstract_sms`. Secondary = AppStract only when the primary is OneSignal and `fallback_enabled`. OneSignal SMS needs `smsFrom`.
3. **Other E.164** (`^\+[1-9]\d{7,14}$`, not `+233`): `international_sms_enabled` must be true, the number must start with one of `sms_country_prefixes` (longest match), OneSignal must be live with `smsFrom`, and today's (Africa/Accra day) count of international SMS attempts that were not `skipped` must be below `international_daily_cap`; for `otp` also `otp_via_onesignal` and `international_otp_enabled`. Otherwise `blocked` = `international_off`, `country_not_allowed`, `daily_cap`, `provider_off` or `otp_international_off`. One attempt only (OneSignal); RCS→SMS is OneSignal's (development-plan N4).
4. **Push:** `push_enabled`, OneSignal live, the surface's app id and key present, ≥ 1 active subscription → one OneSignal push attempt; otherwise nothing is written.
5. **Not texted:** unverified phones, `contactPhone`, placeholder emails, chat visitors — except `chat_reply_visitor_sms` (§8.2, Ghana only, its own caps), which dispatch routes as a Ghana `message`.

### 13.3 Fallback (dispatch)

- At most one fallback per message (≤ 2 attempts; `seq` 1..2; a test send never falls back).
- Fallback only after a **definite refusal**: local validation (`Invalid`), provider not live, HTTP 400/401/402/403/409/429 (AppStract `validation_error`, `invalid_recipient`, `invalid_api_key`, `insufficient_balance`, `sender_id_not_approved`, `ip_not_allowed`, `account_suspended`, `idempotency_conflict`, `rate_limited`; OneSignal `BadRequest`, `Unauthorized`, `RateLimited`).
- **Never** after `Timeout`, `Server` (5xx) or `Network` (ambiguous: the attempt is `failed` with `error_code` `<provider>.ambiguous` and the message stops), after `NotSubscribed`/opt-out (`suppressed`), or after any asynchronous report.
- Each try is its own `notification_attempts` row, written `queued` **before** the call and finished after it, outside any business transaction (as `/internal/otp` today).

### 13.4 Caps (adds to `api.md` §19.1 and §8.3)

| Cap | Limit | Answer |
|---|---|---|
| International SMS, all purposes | `international_daily_cap` per org per Africa/Accra day (default 100, 0..2000) | message `skipped` `sms.daily_cap`; codes `429` |
| International one-time codes, global | 20 per hour per org | `429`, one `error` log line with the count |
| International one-time codes, per prefix | 5 per hour per matched prefix | `429` |
| Ghana one-time codes | the existing 300 per hour (any provider) | unchanged |

## 14. Notification events, push and in-app texts (`features/notifications/events.rs`)

### 14.1 Catalogue (texts are final; `{…}` are escaped variables, never HTML)

| Event | Topic | Audience / recipients | In-app title | In-app body | Link path | Email / SMS template (unchanged) |
|---|---|---|---|---|---|---|
| `booking.requested` | bookings | the booking's guest user | `Request {ref} received` | `We reply within {holdHours} hours about {propertyName}.` | `/bookings/{ref}` | `booking_requested_guest` / `booking_requested_sms` |
| `booking.confirmed` | bookings | guest | `Booking {ref} is confirmed` | `{propertyName}, {stayDates}. Pay to secure your stay.` (when payment is due) or `{propertyName}, {stayDates}.` | `/bookings/{ref}` | `booking_confirmed` / `booking_confirmed_sms` |
| `booking.declined` | bookings | guest | `We could not confirm {ref}` | `See the details for {propertyName}.` | `/bookings/{ref}` | `booking_declined` / `booking_declined_sms` |
| `booking.cancelled` | bookings | guest | `Booking {ref} is cancelled` | `{propertyName}, {stayDates}.` | `/bookings/{ref}` | `booking_cancelled` / – |
| `booking.quote_ready` | payments | guest | `Your extras for {ref} are priced` | `Check the new total and pay to secure your stay.` | `/bookings/{ref}` | – / – |
| `payment.received` | payments | guest | `Payment received for {ref}` | `Thank you. Your stay at {propertyName} is paid.` | `/bookings/{ref}` | – / – |
| `review.requested` | reviews | guest (when the stay has a guest user) | `How was {propertyName}?` | `Tell us about your stay. The link is in your email.` | `/bookings/{ref}` | `review_request` / `review_request_sms` |
| `chat.reply` | chat | the conversation's linked guest user | `Ebaar Homes replied` | `Open the chat to read the reply.` | `/?chat=open` | `chat_reply_visitor` / `chat_reply_visitor_sms` |
| `staff.booking_requested` | bookings | O, A, M, S members | `New booking request {ref}` | `{propertyName}, {stayDates}, {guestCount} guests.` | `/reservations/{id}` | `booking_requested_staff` / – |
| `staff.booking_cancelled` | bookings | O, A, M, S | `Booking {ref} was cancelled` | `{propertyName}, {stayDates}. Cancelled by {cancelledBy}.` | `/reservations/{id}` | `booking_cancelled` / – |
| `staff.payment_received` | payments | O, A, M | `Payment received for {ref}` | `{amount} for {propertyName}.` (`GHS 2,850.00`) | `/reservations/{id}` | – / – |
| `staff.review_submitted` | reviews | O, A, M, S | `New {rating}-star review` | `{propertyName}.` | `/reviews` | – / – |
| `staff.chat_waiting` | chat | O, A, M, S | `{count} chat(s) waiting` | `The oldest has waited {oldestWait}.` | `/chat` | `chat_waiting_staff` / `chat_waiting_staff_sms` |
| `staff.sms_balance_low` | account | owners | `SMS balance is low` | `AppStract balance is {balance} {currency}. Top up to keep texts going.` | `/settings/integrations` | – / – |
| `staff.sender_id_updated` | account | owners | `Sender ID {name} is {status}` | `{rejectionReason}` or `` | `/settings/integrations` | – / – |

Push uses the in-app title and body (body cut to 140 chars). Guest pushes and the guest feed belong to the `web` surface; staff ones to `admin`. **Never** in a push or in-app text: door code, Wi-Fi password, street address, one-time codes, review tokens, another guest's name for a guest, phone numbers or emails.

### 14.2 Fan-out rule

`fanout::emit(ctx, org_id, event, recipients, vars)` runs **after** the business transaction commits; for each recipient user: insert the in-app row (`dedupe_key` = `<event>:<entity id>:<user id>`, so a retried call adds nothing), then push through `dispatch` if allowed (§13.2 rule 4 and the user's preference; one attempt, never a fallback), and email/SMS through the existing template functions only where the table above names a template and the preference allows it (locked rows ignore preferences). A failure never fails the business action (as §6).
