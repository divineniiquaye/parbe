-- Paystack test/live mode (data-model.md §9.4.1, providers.md §7).
-- An attempt belongs to the mode it was created in, so switching the provider between test and
-- live never reuses an open checkout or settles one mode's payment through the other's key.

ALTER TABLE app.payment_attempts
  ADD COLUMN mode text NOT NULL DEFAULT 'test'
  CHECK (mode IN ('test', 'live'));

CREATE INDEX payment_attempts_open_mode_idx
  ON app.payment_attempts (org_id, reservation_id, mode)
  WHERE status = 'initialized';
