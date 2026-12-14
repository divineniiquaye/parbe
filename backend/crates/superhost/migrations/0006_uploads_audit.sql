-- Upload metadata (binaries live in Vercel Blob) and the audit log.
-- Source of truth: docs/contracts/data-model.md §5.5.

CREATE TABLE app.uploads (
  id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id         uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  entity_type    app.upload_entity NOT NULL,
  entity_id      uuid NOT NULL,                 -- polymorphic; existence + org checked in service
  kind           app.upload_kind NOT NULL,      -- derived from content_type
  url            text NOT NULL UNIQUE,          -- https://<store>.public.blob.vercel-storage.com/...
  pathname       text NOT NULL,                 -- org/<orgId>/<entityType>/<entityId>/<name>
  content_type   text NOT NULL,
  size_bytes     bigint NOT NULL CHECK (size_bytes > 0 AND size_bytes <= 26214400),
  original_name  text NOT NULL DEFAULT '',
  caption        text NOT NULL DEFAULT '',
  uploaded_by    uuid NOT NULL REFERENCES app.users(id),
  created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX uploads_entity_idx ON app.uploads (org_id, entity_type, entity_id, created_at);

CREATE TABLE app.audit_log (
  id             bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  org_id         uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  actor_user_id  uuid REFERENCES app.users(id) ON DELETE SET NULL,  -- null = system (ical sync)
  action         text NOT NULL,          -- '<entity>.<verb>', e.g. 'reservation.check_out'
  entity_type    text NOT NULL,          -- 'property' | 'listing' | 'reservation' | ...
  entity_id      uuid,
  changes        jsonb NOT NULL DEFAULT '{}'::jsonb,  -- {"before":{...},"after":{...}} redacted
  created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX audit_org_created_idx ON app.audit_log (org_id, created_at DESC, id DESC);
CREATE INDEX audit_entity_idx      ON app.audit_log (org_id, entity_type, entity_id);
