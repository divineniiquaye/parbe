-- Schema, enums and the timestamp trigger helper.
-- Append-only once committed: add a new file, never edit one that has shipped.

CREATE SCHEMA IF NOT EXISTS app;

CREATE TYPE app.member_role       AS ENUM ('owner', 'admin', 'member');
CREATE TYPE app.invitation_status AS ENUM ('pending', 'accepted', 'revoked');

CREATE FUNCTION app.set_updated_at() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN NEW.updated_at = now(); RETURN NEW; END $$;
