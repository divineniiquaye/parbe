-- Ebaar Homes staff contacts (part 10): invitations can be sent to a phone number.
-- Source of truth: docs/contracts/data-model.md §2. Append-only once committed.
--
-- The table already has email-only rows. Adding the nullable phone and relaxing email keeps every
-- existing row valid; the check allows exactly one contact so a pending invitation is addressed to
-- one place and one delivery path.

ALTER TABLE app.invitations ALTER COLUMN email DROP NOT NULL;
ALTER TABLE app.invitations ADD COLUMN phone text;

ALTER TABLE app.invitations
  ADD CONSTRAINT invitations_one_contact CHECK (num_nonnulls(email, phone) = 1),
  ADD CONSTRAINT invitations_phone_e164 CHECK (phone IS NULL OR phone ~ '^\+[1-9][0-9]{7,14}$');

DROP INDEX app.invitations_pending_key;
DROP INDEX app.invitations_email_pending_idx;

CREATE UNIQUE INDEX invitations_pending_email_key
  ON app.invitations (org_id, email)
  WHERE status = 'pending' AND email IS NOT NULL;
CREATE UNIQUE INDEX invitations_pending_phone_key
  ON app.invitations (org_id, phone)
  WHERE status = 'pending' AND phone IS NOT NULL;
CREATE INDEX invitations_email_pending_idx
  ON app.invitations (email)
  WHERE status = 'pending' AND email IS NOT NULL;
CREATE INDEX invitations_phone_pending_idx
  ON app.invitations (phone)
  WHERE status = 'pending' AND phone IS NOT NULL;
