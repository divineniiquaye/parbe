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
