-- Ebaar Homes contact inbox (part 11): messages sent from the website contact page.
-- Source of truth: docs/contracts/data-model.md §9.3. Append-only once committed.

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

CREATE INDEX contact_messages_org_created_idx
  ON app.contact_messages (org_id, created_at DESC, id);
CREATE INDEX contact_messages_org_status_created_idx
  ON app.contact_messages (org_id, status, created_at DESC, id);
CREATE INDEX contact_messages_email_recent_idx
  ON app.contact_messages (org_id, email, created_at DESC);
