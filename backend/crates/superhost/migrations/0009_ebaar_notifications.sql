-- Ebaar Homes notifications (part 9 of 9): provider settings (encrypted secrets) and the
-- notification log. Secrets never leave the database in plaintext: see secret_ciphertext.
-- Source of truth: docs/contracts/data-model.md §9.3, providers.md. Append-only once committed.
-- Both tables are new and empty, so nothing here touches existing rows.

CREATE TABLE app.provider_settings (
  id                     uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id                 uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  provider               app.provider NOT NULL,
  status                 app.provider_status NOT NULL DEFAULT 'disabled',
  config                 jsonb NOT NULL DEFAULT '{}'::jsonb,   -- non-secret: fromEmail, fromName, replyTo, senderId
  secret_ciphertext      bytea,                                -- AES-256-GCM of the JSON secret map, tag appended
  secret_nonce           bytea CHECK (secret_nonce IS NULL OR length(secret_nonce) = 12),
  secret_last4           jsonb NOT NULL DEFAULT '{}'::jsonb,   -- {"apiKey":"9f2c"}, never the secret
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
