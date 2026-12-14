-- Identity and tenancy: users (mirror of Better Auth), organizations, members, invitations.
-- Source of truth: docs/contracts/data-model.md §5.1.

CREATE TABLE app.users (
  id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  auth_user_id  text NOT NULL UNIQUE,              -- public."user".id (text)
  email         text NOT NULL,                     -- stored lowercased
  name          text NOT NULL DEFAULT '',
  created_at    timestamptz NOT NULL DEFAULT now(),
  updated_at    timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX users_email_key ON app.users (email);
CREATE TRIGGER users_updated_at BEFORE UPDATE ON app.users
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();

CREATE TABLE app.organizations (
  id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  name              text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
  is_personal       boolean NOT NULL DEFAULT false,
  default_currency  char(3) NOT NULL DEFAULT 'USD' CHECK (default_currency ~ '^[A-Z]{3}$'),
  timezone          text NOT NULL DEFAULT 'UTC',   -- IANA name, validated in service
  created_by        uuid NOT NULL REFERENCES app.users(id),
  created_at        timestamptz NOT NULL DEFAULT now(),
  updated_at        timestamptz NOT NULL DEFAULT now()
);
-- One personal org per user (onboarding idempotency).
CREATE UNIQUE INDEX organizations_personal_key ON app.organizations (created_by) WHERE is_personal;
CREATE TRIGGER organizations_updated_at BEFORE UPDATE ON app.organizations
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();

CREATE TABLE app.members (
  id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id      uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  user_id     uuid NOT NULL REFERENCES app.users(id) ON DELETE CASCADE,
  role        app.member_role NOT NULL,
  created_at  timestamptz NOT NULL DEFAULT now(),
  updated_at  timestamptz NOT NULL DEFAULT now(),
  UNIQUE (org_id, user_id)
);
CREATE INDEX members_user_idx ON app.members (user_id);
CREATE TRIGGER members_updated_at BEFORE UPDATE ON app.members
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();

CREATE TABLE app.invitations (
  id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id       uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  email        text NOT NULL CHECK (email = lower(email)),
  role         app.member_role NOT NULL,
  status       app.invitation_status NOT NULL DEFAULT 'pending',
  invited_by   uuid NOT NULL REFERENCES app.users(id),
  accepted_at  timestamptz,
  created_at   timestamptz NOT NULL DEFAULT now(),
  updated_at   timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX invitations_pending_key ON app.invitations (org_id, email) WHERE status = 'pending';
CREATE INDEX invitations_email_pending_idx ON app.invitations (email) WHERE status = 'pending';
CREATE TRIGGER invitations_updated_at BEFORE UPDATE ON app.invitations
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();
