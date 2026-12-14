-- Guest booking times (data-model.md §9.4, api.md §16/§17.1).
-- A booking carries the arrival/start time and departure/end time chosen within the property's
-- access window. A space can be booked for one day: its check_out is the next calendar day for the
-- occupancy calendar, while same_day tells the UI to show the single service date.

ALTER TABLE app.reservations
  ADD COLUMN start_time time,
  ADD COLUMN end_time   time,
  ADD COLUMN same_day   boolean NOT NULL DEFAULT false;
