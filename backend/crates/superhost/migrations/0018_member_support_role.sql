-- 0018_member_support_role.sql
-- Support role (data-model.md §10.8, api.md §21): runs guests' stays, reviews, messages and chat.
ALTER TYPE app.member_role ADD VALUE IF NOT EXISTS 'support' AFTER 'manager';
