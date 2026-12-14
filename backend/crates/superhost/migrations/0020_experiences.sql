-- 0020_experiences.sql
-- Bookable experiences and the extras on a booking (data-model.md §11, api.md §31).
ALTER TABLE app.reservations
  ADD COLUMN experiences_minor bigint NOT NULL DEFAULT 0 CHECK (experiences_minor >= 0);

CREATE TABLE app.experiences (
  id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id       uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  title        text NOT NULL CHECK (length(btrim(title)) BETWEEN 3 AND 120),
  summary      text NOT NULL CHECK (length(btrim(summary)) BETWEEN 3 AND 300),
  pricing_mode text NOT NULL CHECK (pricing_mode IN ('fixed', 'dynamic')),
  price_minor  bigint CHECK (price_minor IS NULL OR price_minor > 0),
  currency     text NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
  image_url    text CHECK (image_url IS NULL OR image_url ~ '^(https://|/)'),
  position     integer NOT NULL DEFAULT 0 CHECK (position >= 0),
  active       boolean NOT NULL DEFAULT true,
  created_by   uuid REFERENCES app.users(id) ON DELETE SET NULL,
  updated_by   uuid REFERENCES app.users(id) ON DELETE SET NULL,
  created_at   timestamptz NOT NULL DEFAULT now(),
  updated_at   timestamptz NOT NULL DEFAULT now(),
  CHECK ((pricing_mode = 'fixed') = (price_minor IS NOT NULL))
);
CREATE UNIQUE INDEX experiences_title_key ON app.experiences (org_id, lower(title));
CREATE INDEX experiences_org_active_idx ON app.experiences (org_id, active, position, id);
CREATE TRIGGER experiences_updated_at BEFORE UPDATE ON app.experiences
  FOR EACH ROW EXECUTE FUNCTION app.set_updated_at();

CREATE TABLE app.reservation_experiences (
  id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id           uuid NOT NULL REFERENCES app.organizations(id) ON DELETE CASCADE,
  reservation_id   uuid NOT NULL REFERENCES app.reservations(id) ON DELETE CASCADE,
  experience_id    uuid REFERENCES app.experiences(id) ON DELETE SET NULL,
  title            text NOT NULL CHECK (length(btrim(title)) BETWEEN 3 AND 120),
  pricing_mode     text NOT NULL CHECK (pricing_mode IN ('fixed', 'dynamic')),
  unit_price_minor bigint CHECK (unit_price_minor IS NULL OR unit_price_minor > 0),
  currency         text NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
  note             text CHECK (note IS NULL OR length(note) <= 500),
  quote_status     text NOT NULL CHECK (quote_status IN ('fixed', 'pending', 'quoted', 'declined')),
  quoted_at        timestamptz,
  quoted_by        uuid REFERENCES app.users(id) ON DELETE SET NULL,
  created_at       timestamptz NOT NULL DEFAULT now(),
  UNIQUE (reservation_id, experience_id),
  CHECK ((quote_status IN ('fixed', 'quoted')) = (unit_price_minor IS NOT NULL)),
  CHECK ((quote_status IN ('quoted', 'declined')) = (quoted_at IS NOT NULL)),
  CHECK ((quote_status = 'fixed') = (pricing_mode = 'fixed')),
  CHECK (quoted_by IS NULL OR quoted_at IS NOT NULL)
);
CREATE INDEX reservation_experiences_reservation_idx
  ON app.reservation_experiences (reservation_id, created_at);
CREATE INDEX reservation_experiences_pending_idx
  ON app.reservation_experiences (org_id) WHERE quote_status = 'pending';

-- The storefront's ten experiences, all dynamic until the owner sets a price (no invented prices).
-- Six carry the website's brand photographs; the rest show the brand panel.
INSERT INTO app.experiences (org_id, title, summary, pricing_mode, currency, image_url, position)
SELECT o.id, v.title, v.summary, 'dynamic',
       COALESCE((SELECT min(l.currency) FROM app.listings l
                  WHERE l.org_id = o.id AND l.status = 'active'), o.default_currency),
       v.image_url, v.position
  FROM app.organizations o
 CROSS JOIN (VALUES
   (0, 'Airport pickup and drop-off', 'A driver to meet you on arrival or take you to your flight.', '/experiences/airport.webp'),
   (1, 'Private transportation and car rentals', 'A car with a driver for the day, or a car to drive yourself during your stay.', '/experiences/transport.webp'),
   (2, 'Private chef and catering', 'A chef to cook in your apartment, or catering for a gathering in one of our spaces.', '/experiences/chef.webp'),
   (3, 'Grocery shopping and pre-arrival stocking', 'Your kitchen stocked before you arrive, from a list you send us.', NULL),
   (4, 'Spa and wellness', 'Massage and wellness treatments, arranged at your apartment or nearby.', '/experiences/wellness.webp'),
   (5, 'Additional housekeeping and laundry', 'Extra cleaning during your stay, and laundry.', NULL),
   (6, 'Guided tours and cultural experiences', 'Guided visits in and around Accra.', '/experiences/tours.webp'),
   (7, 'Romantic getaway packages', 'Flowers, a set table or a private dinner, arranged for your stay.', NULL),
   (8, 'Birthday and anniversary packages', 'Decorations, a cake or a meal to mark the day.', '/experiences/celebration.webp'),
   (9, 'Bridal and groom preparation packages', 'A calm place to get ready, with the services you ask for on the day.', NULL)
 ) AS v(position, title, summary, image_url)
 WHERE o.is_storefront
ON CONFLICT DO NOTHING;
