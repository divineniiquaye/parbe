-- The audit log: one row per write, written in the same transaction.

CREATE TABLE app.audit_log (
  id             bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  org_id         uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  actor_user_id  uuid REFERENCES app.users(id) ON DELETE SET NULL,  -- null = system
  action         text NOT NULL,          -- '<entity>.<verb>', e.g. 'invitation.revoke'
  entity_type    text NOT NULL,          -- 'organization' | 'member' | 'invitation' | ...
  entity_id      uuid,
  changes        jsonb NOT NULL DEFAULT '{}'::jsonb,  -- {"before":{...},"after":{...}} redacted
  created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX audit_org_created_idx ON app.audit_log (org_id, created_at DESC, id DESC);
CREATE INDEX audit_entity_idx      ON app.audit_log (org_id, entity_type, entity_id);
