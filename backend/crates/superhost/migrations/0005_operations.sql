-- Operations: cleaning tasks and checklist items, maintenance tickets and comments.
-- Source of truth: docs/contracts/data-model.md §5.4.

CREATE TABLE app.cleaning_tasks (
  id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id            uuid NOT NULL,
  property_id       uuid NOT NULL,
  reservation_id    uuid UNIQUE REFERENCES app.reservations(id) ON DELETE SET NULL, -- one turnover per reservation
  kind              app.cleaning_kind NOT NULL,
  status            app.cleaning_status NOT NULL DEFAULT 'scheduled',
  scheduled_for     date NOT NULL,
  assignee_user_id  uuid REFERENCES app.users(id) ON DELETE SET NULL,
  notes             text NOT NULL DEFAULT '',
  issue_note        text NOT NULL DEFAULT '',
  started_at        timestamptz,
  completed_at      timestamptz,
  created_by        uuid REFERENCES app.users(id),
  created_at        timestamptz NOT NULL DEFAULT now(),
  updated_at        timestamptz NOT NULL DEFAULT now(),
  CHECK (kind = 'turnover' OR reservation_id IS NULL),       -- adhoc tasks have no reservation
  CHECK ((status = 'done') = (completed_at IS NOT NULL)),
  FOREIGN KEY (property_id, org_id) REFERENCES app.properties(id, org_id) ON DELETE CASCADE
);
CREATE INDEX cleaning_org_date_idx     ON app.cleaning_tasks (org_id, scheduled_for);
CREATE INDEX cleaning_assignee_idx     ON app.cleaning_tasks (assignee_user_id, status);
CREATE TRIGGER cleaning_tasks_updated_at BEFORE UPDATE ON app.cleaning_tasks
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();

CREATE TABLE app.cleaning_task_items (
  id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id      uuid NOT NULL,
  task_id     uuid NOT NULL REFERENCES app.cleaning_tasks(id) ON DELETE CASCADE,
  position    integer NOT NULL CHECK (position >= 0),
  label       text NOT NULL CHECK (length(label) BETWEEN 1 AND 200),
  done        boolean NOT NULL DEFAULT false,
  done_at     timestamptz,
  done_by     uuid REFERENCES app.users(id),
  CHECK (done = (done_at IS NOT NULL))
);
CREATE INDEX cleaning_items_task_idx ON app.cleaning_task_items (task_id, position);

CREATE TABLE app.maintenance_tickets (
  id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id            uuid NOT NULL,
  property_id       uuid NOT NULL,
  title             text NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
  description       text NOT NULL DEFAULT '',
  priority          app.ticket_priority NOT NULL DEFAULT 'medium',
  status            app.ticket_status NOT NULL DEFAULT 'open',
  assignee_user_id  uuid REFERENCES app.users(id) ON DELETE SET NULL,
  vendor_name       text NOT NULL DEFAULT '',
  cost_minor        bigint CHECK (cost_minor >= 0),
  cost_currency     char(3) CHECK (cost_currency ~ '^[A-Z]{3}$'),
  reported_by       uuid NOT NULL REFERENCES app.users(id),
  cleaning_task_id  uuid REFERENCES app.cleaning_tasks(id) ON DELETE SET NULL, -- raised from a turnover
  resolved_at       timestamptz,
  created_at        timestamptz NOT NULL DEFAULT now(),
  updated_at        timestamptz NOT NULL DEFAULT now(),
  CHECK ((cost_minor IS NULL) = (cost_currency IS NULL)),
  CHECK ((status = 'resolved') = (resolved_at IS NOT NULL)),
  FOREIGN KEY (property_id, org_id) REFERENCES app.properties(id, org_id) ON DELETE CASCADE
);
CREATE INDEX tickets_org_status_idx ON app.maintenance_tickets (org_id, status, priority);
CREATE INDEX tickets_assignee_idx   ON app.maintenance_tickets (assignee_user_id, status);
CREATE TRIGGER maintenance_tickets_updated_at BEFORE UPDATE ON app.maintenance_tickets
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();

CREATE TABLE app.ticket_comments (
  id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id          uuid NOT NULL,
  ticket_id       uuid NOT NULL REFERENCES app.maintenance_tickets(id) ON DELETE CASCADE,
  author_user_id  uuid NOT NULL REFERENCES app.users(id),
  body            text NOT NULL CHECK (length(body) BETWEEN 1 AND 5000),
  created_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ticket_comments_ticket_idx ON app.ticket_comments (ticket_id, created_at);
