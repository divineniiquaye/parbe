-- Calendar: reservations and blocks, with DB-enforced no-overlap per property.
-- Source of truth: docs/contracts/data-model.md §5.3. Ranges are half-open [start, end).

CREATE TABLE app.reservations (
  id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id        uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  property_id   uuid NOT NULL,
  listing_id    uuid NOT NULL,
  source        app.calendar_source NOT NULL DEFAULT 'manual',
  external_uid  text,                                   -- iCal UID when source = 'ical'
  status        app.reservation_status NOT NULL DEFAULT 'confirmed',
  guest_name    text NOT NULL DEFAULT '',
  guest_email   text,
  guest_phone   text,
  guest_count   smallint NOT NULL DEFAULT 1 CHECK (guest_count >= 1),
  check_in      date NOT NULL,
  check_out     date NOT NULL,
  stay          daterange GENERATED ALWAYS AS (daterange(check_in, check_out, '[)')) STORED,
  total_minor   bigint CHECK (total_minor >= 0),
  currency      char(3) CHECK (currency ~ '^[A-Z]{3}$'),
  notes         text NOT NULL DEFAULT '',
  created_by    uuid REFERENCES app.users(id),          -- null for ical
  checked_in_at  timestamptz,
  checked_out_at timestamptz,
  cancelled_at   timestamptz,
  created_at    timestamptz NOT NULL DEFAULT now(),
  updated_at    timestamptz NOT NULL DEFAULT now(),
  CHECK (check_out > check_in),
  CHECK ((total_minor IS NULL) = (currency IS NULL)),
  CHECK ((source = 'ical') = (external_uid IS NOT NULL)),
  FOREIGN KEY (listing_id, property_id) REFERENCES app.listings(id, property_id) ON DELETE CASCADE,
  CONSTRAINT reservations_no_overlap
    EXCLUDE USING gist (property_id WITH =, stay WITH &&) WHERE (status <> 'cancelled')
);
CREATE UNIQUE INDEX reservations_ical_uid_key ON app.reservations (listing_id, external_uid) WHERE external_uid IS NOT NULL;
CREATE INDEX reservations_org_check_in_idx  ON app.reservations (org_id, check_in);
CREATE INDEX reservations_org_check_out_idx ON app.reservations (org_id, check_out);
CREATE INDEX reservations_property_stay_idx ON app.reservations USING gist (property_id, stay);
CREATE TRIGGER reservations_updated_at BEFORE UPDATE ON app.reservations
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();

CREATE TABLE app.blocks (
  id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id        uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  property_id   uuid NOT NULL,
  listing_id    uuid NOT NULL,                          -- the listing it was created from
  source        app.calendar_source NOT NULL DEFAULT 'manual',
  external_uid  text,
  starts_on     date NOT NULL,
  ends_on       date NOT NULL,                          -- exclusive
  span          daterange GENERATED ALWAYS AS (daterange(starts_on, ends_on, '[)')) STORED,
  reason        text NOT NULL DEFAULT '',
  created_by    uuid REFERENCES app.users(id),
  created_at    timestamptz NOT NULL DEFAULT now(),
  updated_at    timestamptz NOT NULL DEFAULT now(),
  CHECK (ends_on > starts_on),
  CHECK ((source = 'ical') = (external_uid IS NOT NULL)),
  FOREIGN KEY (listing_id, property_id) REFERENCES app.listings(id, property_id) ON DELETE CASCADE,
  CONSTRAINT blocks_no_overlap EXCLUDE USING gist (property_id WITH =, span WITH &&)
);
CREATE UNIQUE INDEX blocks_ical_uid_key ON app.blocks (listing_id, external_uid) WHERE external_uid IS NOT NULL;
CREATE INDEX blocks_property_span_idx ON app.blocks USING gist (property_id, span);
CREATE TRIGGER blocks_updated_at BEFORE UPDATE ON app.blocks
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();
