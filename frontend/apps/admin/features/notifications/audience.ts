import type { MemberRole } from "@superhost/validation";

/*
 * Which staff roles get notification topics (api.md §32.1): owners, admins, managers and support do;
 * cleaners and maintenance have none. The API decides what a role may send and read; this only picks
 * the words a screen shows when there is nothing to list.
 */

export const NO_ROLE_NOTIFICATIONS = "There are no notifications for your role yet.";
export const NO_NOTIFICATIONS = "No notifications yet.";

const ROLES_WITHOUT_TOPICS: ReadonlySet<MemberRole> = new Set<MemberRole>([
  "cleaner",
  "maintenance",
]);

export function hasNotificationTopics(role: MemberRole): boolean {
  return !ROLES_WITHOUT_TOPICS.has(role);
}

export function emptyInboxText(role: MemberRole): string {
  return hasNotificationTopics(role) ? NO_NOTIFICATIONS : NO_ROLE_NOTIFICATIONS;
}
