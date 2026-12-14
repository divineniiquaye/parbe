-- 0021_notification_enums.sql
-- Notifications (lane L13), part 1 of 2: enum values only. Source of truth: data-model.md §12.2.
ALTER TYPE app.provider             ADD VALUE IF NOT EXISTS 'onesignal';
ALTER TYPE app.notification_channel ADD VALUE IF NOT EXISTS 'push';
ALTER TYPE app.notification_status  ADD VALUE IF NOT EXISTS 'delivered';
ALTER TYPE app.notification_status  ADD VALUE IF NOT EXISTS 'undelivered';
ALTER TYPE app.notification_status  ADD VALUE IF NOT EXISTS 'expired';
ALTER TYPE app.notification_status  ADD VALUE IF NOT EXISTS 'bounced';
ALTER TYPE app.notification_status  ADD VALUE IF NOT EXISTS 'suppressed';
