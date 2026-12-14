-- SuperHost data schema, part 1: schema, extensions, enums, trigger helper.
-- Source of truth: docs/contracts/data-model.md §4. Append-only once committed.

CREATE SCHEMA IF NOT EXISTS app;
CREATE EXTENSION IF NOT EXISTS btree_gist;

CREATE TYPE app.member_role        AS ENUM ('owner','manager','cleaner','maintenance');
CREATE TYPE app.invitation_status  AS ENUM ('pending','accepted','revoked');
CREATE TYPE app.channel            AS ENUM ('airbnb','vrbo','booking','direct');
CREATE TYPE app.listing_status     AS ENUM ('active','paused','draft');
CREATE TYPE app.reservation_status AS ENUM ('tentative','confirmed','checked_in','checked_out','cancelled');
CREATE TYPE app.calendar_source    AS ENUM ('manual','ical');
CREATE TYPE app.ical_sync_status   AS ENUM ('ok','error');
CREATE TYPE app.cleaning_kind      AS ENUM ('turnover','adhoc');
CREATE TYPE app.cleaning_status    AS ENUM ('scheduled','in_progress','done','issue');
CREATE TYPE app.ticket_priority    AS ENUM ('low','medium','high','urgent');
CREATE TYPE app.ticket_status      AS ENUM ('open','in_progress','waiting','resolved');
CREATE TYPE app.upload_entity      AS ENUM ('property','listing','maintenance_ticket','cleaning_task');
CREATE TYPE app.upload_kind        AS ENUM ('image','document');

CREATE FUNCTION app.set_updated_at() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN NEW.updated_at = now(); RETURN NEW; END $$;
