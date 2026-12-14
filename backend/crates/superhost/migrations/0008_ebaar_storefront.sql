-- Ebaar Homes storefront (part 8 of 9): storefront flag, user mirror columns, property website
-- fields, public photos, website bookings on reservations.
-- Source of truth: docs/contracts/data-model.md §9.2, §9.3. Append-only once committed.
-- Every ADD COLUMN here has a constant or NULL default, so PostgreSQL 11+ records it without
-- rewriting the table. The CHECK, UNIQUE and FK constraints validate existing rows in one pass
-- under a short ACCESS EXCLUSIVE lock. The tables are small (one org, a few hundred rows), so
-- that lock is brief. Ordinary CREATE INDEX runs inside the migration transaction because sqlx
-- wraps each file in one; CONCURRENTLY cannot run there.

ALTER TABLE app.organizations ADD COLUMN is_storefront boolean NOT NULL DEFAULT false;
CREATE UNIQUE INDEX organizations_storefront_key ON app.organizations ((true)) WHERE is_storefront;

ALTER TABLE app.users
  ADD COLUMN email_verified boolean NOT NULL DEFAULT false,
  ADD COLUMN phone          text,                                   -- E.164, from the phoneNumber claim
  ADD COLUMN phone_verified boolean NOT NULL DEFAULT false;

-- Website fields. A property is on the website when published_at IS NOT NULL, archived_at IS NULL,
-- and it has exactly one listing with channel = 'direct' AND status = 'active' (its price and currency).
ALTER TABLE app.properties
  ADD COLUMN slug               text CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(slug) BETWEEN 3 AND 80),
  ADD COLUMN published_at       timestamptz,
  ADD COLUMN public_title       text NOT NULL DEFAULT '' CHECK (length(public_title) <= 120),   -- '' → falls back to name
  ADD COLUMN public_summary     text NOT NULL DEFAULT '' CHECK (length(public_summary) <= 280),
  ADD COLUMN public_description text NOT NULL DEFAULT '' CHECK (length(public_description) <= 5000),
  ADD COLUMN neighbourhood      text NOT NULL DEFAULT '' CHECK (length(neighbourhood) <= 80),    -- shown instead of the street address
  ADD COLUMN min_nights         smallint NOT NULL DEFAULT 1 CHECK (min_nights BETWEEN 1 AND 30),
  ADD COLUMN max_nights         smallint NOT NULL DEFAULT 30 CHECK (max_nights BETWEEN 1 AND 90),
  ADD CONSTRAINT properties_nights_range CHECK (min_nights <= max_nights),
  ADD CONSTRAINT properties_publish_needs_slug CHECK (published_at IS NULL OR slug IS NOT NULL);
CREATE UNIQUE INDEX properties_org_slug_key ON app.properties (org_id, slug) WHERE slug IS NOT NULL;
CREATE INDEX properties_published_idx ON app.properties (org_id) WHERE published_at IS NOT NULL AND archived_at IS NULL;

-- Public photos: an image upload on a property can be shown on the website, in `position` order.
ALTER TABLE app.uploads
  ADD COLUMN is_public boolean NOT NULL DEFAULT false,
  ADD COLUMN position  integer NOT NULL DEFAULT 0 CHECK (position >= 0),
  ADD CONSTRAINT uploads_public_images_only CHECK (NOT is_public OR (kind = 'image' AND entity_type = 'property'));
CREATE INDEX uploads_public_idx ON app.uploads (entity_id, position) WHERE is_public;

-- Website bookings are reservations with source = 'website' on the property's direct listing.
ALTER TABLE app.reservations
  ADD COLUMN guest_user_id   uuid REFERENCES app.users(id) ON DELETE SET NULL,
  ADD COLUMN booking_ref     text UNIQUE CHECK (booking_ref ~ '^EB-[0-9A-HJKMNP-TV-Z]{6}$'),  -- Crockford base32
  ADD COLUMN hold_expires_at timestamptz,
  ADD COLUMN payment_status  app.payment_status NOT NULL DEFAULT 'not_required',
  ADD COLUMN cancelled_by    app.cancel_actor,
  ADD COLUMN cancel_reason   text NOT NULL DEFAULT '' CHECK (length(cancel_reason) <= 500),
  ADD COLUMN confirmed_at    timestamptz,
  ADD COLUMN idempotency_key uuid,                                  -- guest BookingRequest.idempotencyKey (api.md §16)
  ADD CONSTRAINT reservations_website_ref CHECK (source <> 'website' OR booking_ref IS NOT NULL),
  ADD CONSTRAINT reservations_hold_only_tentative CHECK (hold_expires_at IS NULL OR status IN ('tentative','cancelled'));
CREATE UNIQUE INDEX reservations_guest_idempotency_key ON app.reservations (guest_user_id, idempotency_key)
  WHERE idempotency_key IS NOT NULL;
CREATE INDEX reservations_guest_idx ON app.reservations (guest_user_id, check_in DESC) WHERE guest_user_id IS NOT NULL;
CREATE INDEX reservations_holds_idx ON app.reservations (property_id, hold_expires_at)
  WHERE source = 'website' AND status = 'tentative';
