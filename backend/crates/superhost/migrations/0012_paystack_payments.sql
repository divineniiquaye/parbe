-- Ebaar Homes Paystack payments (part 12): provider credentials, booking payment attempts and
-- webhook receipts. Source of truth: docs/contracts/data-model.md §9.3, providers.md §2.
-- Append-only once committed. The new enum values are not written in this transaction.

ALTER TYPE app.provider ADD VALUE IF NOT EXISTS 'paystack';
ALTER TYPE app.payment_status ADD VALUE IF NOT EXISTS 'awaiting_payment';

ALTER TABLE app.reservations
  ADD COLUMN payment_reference   text,
  ADD COLUMN payment_amount_minor bigint CHECK (payment_amount_minor IS NULL OR payment_amount_minor > 0),
  ADD COLUMN payment_currency    text CHECK (payment_currency IS NULL OR payment_currency ~ '^[A-Z]{3}$'),
  ADD COLUMN paid_at             timestamptz;

CREATE TABLE app.payment_attempts (
  id                    uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id                uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  reservation_id        uuid NOT NULL REFERENCES app.reservations(id) ON DELETE CASCADE,
  reference             text NOT NULL UNIQUE CHECK (length(reference) BETWEEN 1 AND 100),
  amount_minor          bigint NOT NULL CHECK (amount_minor > 0),
  currency              text NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
  status                text NOT NULL DEFAULT 'initialized'
                        CHECK (status IN ('initialized','paid','failed','abandoned')),
  authorization_url     text,
  access_code           text,
  provider_transaction_id bigint,
  paid_at               timestamptz,
  created_at            timestamptz NOT NULL DEFAULT now(),
  updated_at            timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX payment_attempts_reservation_idx ON app.payment_attempts (org_id, reservation_id, created_at DESC);
CREATE TRIGGER payment_attempts_updated_at BEFORE UPDATE ON app.payment_attempts
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();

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
CREATE INDEX provider_events_reference_idx ON app.provider_events (provider, provider_reference);
