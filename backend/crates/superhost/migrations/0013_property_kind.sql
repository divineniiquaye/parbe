-- Bookable spaces beside apartments (data-model.md §5.2, §9.3).
-- A space is priced through its direct listing like an apartment, but is counted in days rather
-- than nights in the guest UI. Existing rows stay apartments.

CREATE TYPE app.property_kind AS ENUM ('apartment', 'space');

ALTER TABLE app.properties
  ADD COLUMN kind app.property_kind NOT NULL DEFAULT 'apartment';
