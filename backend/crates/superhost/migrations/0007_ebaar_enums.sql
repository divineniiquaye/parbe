-- Ebaar Homes enums (part 7 of 9): new enum values and types only.
-- Source of truth: docs/contracts/data-model.md §9.3. Append-only once committed.
-- The added 'website' value cannot be used in the transaction that adds it, so this file ships
-- alone and nothing here reads or writes the new values.

ALTER TYPE app.calendar_source ADD VALUE IF NOT EXISTS 'website';   -- booking request from the website
CREATE TYPE app.payment_status       AS ENUM ('not_required','pending','paid','refunded');  -- reserved; only not_required is written in L10
CREATE TYPE app.cancel_actor         AS ENUM ('guest','staff','system');
CREATE TYPE app.provider             AS ENUM ('plunk','appstract_sms');
CREATE TYPE app.provider_status      AS ENUM ('active','disabled','error');
CREATE TYPE app.notification_channel AS ENUM ('email','sms');
CREATE TYPE app.notification_status  AS ENUM ('queued','sent','failed','logged','skipped');
