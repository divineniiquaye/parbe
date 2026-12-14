-- Properties, default turnover checklist, channel listings.
-- Source of truth: docs/contracts/data-model.md §5.2.

CREATE TABLE app.properties (
  id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id           uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  name             text NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
  address_line1    text NOT NULL DEFAULT '',
  address_line2    text NOT NULL DEFAULT '',
  city             text NOT NULL DEFAULT '',
  region           text NOT NULL DEFAULT '',
  postal_code      text NOT NULL DEFAULT '',
  country_code     char(2) CHECK (country_code ~ '^[A-Z]{2}$'),
  timezone         text NOT NULL DEFAULT 'UTC',
  bedrooms         smallint NOT NULL DEFAULT 1 CHECK (bedrooms >= 0),
  bathrooms        smallint NOT NULL DEFAULT 1 CHECK (bathrooms >= 0),
  half_bathrooms   smallint NOT NULL DEFAULT 0 CHECK (half_bathrooms >= 0),
  max_guests       smallint NOT NULL DEFAULT 2 CHECK (max_guests >= 1),
  check_in_time    time NOT NULL DEFAULT '15:00',
  check_out_time   time NOT NULL DEFAULT '11:00',
  wifi_name        text NOT NULL DEFAULT '',
  wifi_password    text NOT NULL DEFAULT '',     -- SENSITIVE
  door_code        text NOT NULL DEFAULT '',     -- SENSITIVE
  parking_info     text NOT NULL DEFAULT '',
  house_rules      text NOT NULL DEFAULT '',
  amenities        text[] NOT NULL DEFAULT '{}', -- free-form tags, lowercased, deduped by service
  notes            text NOT NULL DEFAULT '',
  archived_at      timestamptz,
  created_at       timestamptz NOT NULL DEFAULT now(),
  updated_at       timestamptz NOT NULL DEFAULT now(),
  UNIQUE (id, org_id)
);
CREATE INDEX properties_org_idx ON app.properties (org_id) WHERE archived_at IS NULL;
CREATE TRIGGER properties_updated_at BEFORE UPDATE ON app.properties
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();

CREATE TABLE app.property_checklist_items (   -- the property's default turnover checklist
  id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id       uuid NOT NULL,
  property_id  uuid NOT NULL,
  position     integer NOT NULL CHECK (position >= 0),
  label        text NOT NULL CHECK (length(label) BETWEEN 1 AND 200),
  created_at   timestamptz NOT NULL DEFAULT now(),
  FOREIGN KEY (property_id, org_id) REFERENCES app.properties(id, org_id) ON DELETE CASCADE
);
CREATE INDEX checklist_property_idx ON app.property_checklist_items (property_id, position);

CREATE TABLE app.listings (
  id                   uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id               uuid NOT NULL,
  property_id          uuid NOT NULL,
  channel              app.channel NOT NULL,
  title                text NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
  external_url         text,                                 -- https only (service)
  nightly_price_minor  bigint NOT NULL DEFAULT 0 CHECK (nightly_price_minor >= 0),
  currency             char(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
  status               app.listing_status NOT NULL DEFAULT 'draft',
  ical_import_url      text,                                 -- https only (service)
  ical_export_token    text NOT NULL UNIQUE,                 -- 64 hex chars (two uuid v4 simple)
  last_synced_at       timestamptz,
  last_sync_status     app.ical_sync_status,
  last_sync_error      text,
  created_at           timestamptz NOT NULL DEFAULT now(),
  updated_at           timestamptz NOT NULL DEFAULT now(),
  UNIQUE (id, property_id),
  FOREIGN KEY (property_id, org_id) REFERENCES app.properties(id, org_id) ON DELETE CASCADE
);
CREATE INDEX listings_org_property_idx ON app.listings (org_id, property_id);
CREATE TRIGGER listings_updated_at BEFORE UPDATE ON app.listings
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();
