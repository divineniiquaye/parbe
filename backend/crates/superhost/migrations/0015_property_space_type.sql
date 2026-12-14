-- Space-specific details (data-model.md §5.2, providers.md §7).
-- Apartments leave this null; bookable spaces pick a kind so the admin form and public page can
-- describe a pool, event room or garden instead of a generic property.

CREATE TYPE app.space_type AS ENUM (
  'pool',
  'event_space',
  'garden',
  'rooftop',
  'terrace',
  'courtyard',
  'meeting_room',
  'studio',
  'kitchen',
  'other'
);

ALTER TABLE app.properties
  ADD COLUMN space_type app.space_type;
