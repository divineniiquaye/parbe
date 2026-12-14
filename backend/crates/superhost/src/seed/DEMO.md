# Demo seed notes (GE-23)

`cargo run -p superhost --bin seed` (or `mise run seed:local`) recreates the **Ebaar Homes**
storefront org and the guest-engagement demo rows of `data-model.md` §10.11. It is local and
preview only, refuses `APP_ENV=production`, and is idempotent: a second run deletes and recreates
the org, so every count is the same. The §14.9 demo script of `development-plan.md` runs against
this data.

## 1. Accounts

All six are created by `pnpm --filter @superhost/admin seed:auth` (or `mise run seed:local`) and
marked email-verified there. The password is **`Change-Me-Demo-2026!`**; every address uses the
reserved `.example` TLD, so no real mailbox is ever contacted.

| Email | Role in Ebaar Homes | Phone |
|---|---|---|
| `owner@ebaar.example` | owner | – |
| `manager@ebaar.example` | manager | – |
| `cleaner@ebaar.example` | cleaner | – |
| `fixit@ebaar.example` | maintenance | – |
| `guest@ebaar.example` | guest (no membership) | `+233200000001` (verified) |
| `support@ebaar.example` | support | – |

The support member can read reservations/calendar, confirm/decline, check in/out, request and
moderate reviews, read contact messages and work the chat inbox; it gets `403` on guests,
analytics, team, audit, integrations, org settings and every property/listing/website/cleaning
write (`data-model.md` §10.8).

## 2. What the seed writes

- The six default bot answers (`How do I book?` … `Do you take corporate or long stays?`) and three
  canned replies: `Thanks for your message`, `Check-in details`, `Payment link`.
- Chat: `Waiting visitor` open and waiting **2 h 05 m** (the escalation demo), `Answered visitor`
  open with a support reply and nothing waiting, `Closed visitor` closed by the manager.
- Reviews: four published on **Osu Garden Flat** (5, 5, 4, 5 — average **4.75**, so the Bayesian
  ranking makes it `GUEST CHOICE`), one published on **Labone Courtyard House** (5), and one hidden
  Osu review with the reason *"The guest asked us to take the review down after the issue was
  fixed."* `guest@` owns the fourth Osu review and the completed stay behind it, so their likelihood
  estimate is `HIGH`.
- `Akosua Darko` checked out of Labone **3 hours ago**, with a usable email and **no** review
  request: the automatic-request demo.
- `Yaa Asantewaa` checked in at Osu with **one open manual request**: the staff "Request a review"
  demo.
- Restrictions: `suspended.contact@ebaar.example` suspended until a week from today (confirmed
  upcoming stay at East Legon); `banned.contact@ebaar.example` banned and holding confirmed, unpaid
  website booking `EB-B8N4K2` at Osu (so the reservation, dashboard and chat show `BANNED`).
- Payments on the paid website booking `EB-P9M4Q2` (Labone, `guest@`): attempts `paid`, `failed`,
  `abandoned` and `initialized`; one **processed** refund (GHS 500.00, id `900000101`) and one
  **pending** refund (GHS 250.00, id `900000102`), both on the paid attempt. No refund is issued by
  any code: these rows stand in for what Paystack reports.
- Analytics: 30 days (including today) of normalised page views over `/`, `/homes`, the three home
  pages, `/homes/osu-garden-flat/book`, `/about`, `/experiences`, `/corporate` and `/contact`, with
  rotating referrer hosts, countries and device classes. Visitor hashes are generated MD5s of a seed
  string; no IP address or user agent is stored.

The local seed moves the `guest_engagement` release marker back 30 days (it only ever moves it
earlier) so the "checked out three hours ago" stay is inside the automatic-request window. The
migration instant is normally minutes before the seed and would exclude it. Production never runs
this mode.

## 3. Demo script helpers

Start the API (`mise run dev:api`) before `mise run cron:tick`.

### Automatic review request (`development-plan.md` §14.9 step 6)

The seeded stay is already due. If time has passed, move it back again:

```sql
UPDATE app.reservations
   SET checked_out_at = now() - interval '3 hours'
 WHERE org_id = (SELECT id FROM app.organizations WHERE is_storefront)
   AND status = 'checked_out'
   AND guest_name = 'Akosua Darko';
```

Then:

```bash
mise run cron:tick
```

The tick inserts one `auto` request with `email_status = 'logged'` and one `review_request` row in
`app.notification_log`. The notification service stores only the token's SHA-256 hash and the log
sender does not print the message body, so the automatic link cannot be recovered from the database.
The `/reviews/<token>` page (GE-15) opens the form. To exercise it with a known token, insert a
manual request with a token you chose, open `${WEB_URL}/reviews/<token>`, or call
`POST /v1/public/reviews/lookup` and `POST /v1/public/reviews/submit` with it. This SQL uses the
literal token `demo-review-token-0123456789abcdefghijklmno` (43 base64url characters):

```sql
INSERT INTO app.review_requests
    (org_id, reservation_id, kind, token_hash, requested_by, email_status, expires_at, created_at)
SELECT o.id, r.id, 'manual',
       encode(sha256(convert_to('demo-review-token-0123456789abcdefghijklmno', 'UTF8')), 'hex'),
       (SELECT user_id FROM app.members WHERE org_id = o.id AND role = 'support' LIMIT 1),
       'logged', now() + interval '30 days', now()
  FROM app.organizations o
  JOIN app.reservations r ON r.org_id = o.id
 WHERE o.is_storefront AND r.guest_name = 'Akosua Darko';
```

The link is single use: after a submit, `lookup` answers `reviewed` and the review appears in the
property's public review list. Re-run the seed for a clean link.

### Hourly escalation gate (§14.9 step 4)

The first tick sends the `chat_waiting_staff` digest for `Waiting visitor` and writes one
`app.chat_escalations` row. To make a second conversation wait through the gate, run this in one
transaction (the answered conversation is reused so the seeded waiting count stays one before the
demo):

```sql
BEGIN;

WITH target AS (
    SELECT c.id, c.org_id, c.last_seq
      FROM app.chat_conversations c
      JOIN app.organizations o ON o.id = c.org_id AND o.is_storefront
     WHERE c.contact_name = 'Answered visitor'
)
INSERT INTO app.chat_messages (org_id, conversation_id, seq, author_kind, body, created_at)
SELECT org_id, id, last_seq + 1, 'visitor', 'One more question about check-in.',
       now() - interval '2 hours'
  FROM target;

UPDATE app.chat_conversations c
   SET last_seq = c.last_seq + 1,
       awaiting_since = now() - interval '2 hours',
       escalated_for = NULL,
       ack_for = now() - interval '2 hours',
       handoff_at = COALESCE(c.handoff_at, now() - interval '2 hours'),
       last_message_at = now() - interval '2 hours',
       visitor_read_seq = c.last_seq + 1
  FROM app.organizations o
 WHERE o.id = c.org_id AND o.is_storefront
   AND c.contact_name = 'Answered visitor';

COMMIT;
```

A second `mise run cron:tick` within the hour sends nothing (the gate checks
`chat_escalations.created_at > now() - interval '60 minutes'`) and leaves
`chat_conversations.escalated_for` `NULL` on `Answered visitor`.

### Reset

The seed is the reset: re-run `mise run seed:local`. It recreates the org, its chat, reviews,
restrictions, attempts, refunds and analytics rows, and moves the release marker back again. The
`initialized` payment attempt is ten minutes old when seeded; `payments.abandon` turns it
`abandoned` after an hour, so re-run the seed before demonstrating the four attempt states again.
