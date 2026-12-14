-- Team admin role (data-model.md §7, api.md §0.5/§3).
-- An admin runs the same operations as a manager and can manage non-owner team members, but only
-- an owner can edit org settings, integrations or grant/revoke owner and admin roles.

ALTER TYPE app.member_role ADD VALUE IF NOT EXISTS 'admin' BEFORE 'manager';
