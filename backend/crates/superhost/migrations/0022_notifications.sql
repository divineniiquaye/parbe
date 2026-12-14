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
