/*
 * The only routes this feature calls (api.md §32.6 to §32.8, §32.10). A guest reaches the guest
 * routes; staff, integration and internal routes are not in this file,
 * and the source guard in `guard.test.ts` keeps them out of the feature.
 */

export const GUEST_NOTIFICATIONS = "/v1/guest/notifications";
export const GUEST_NOTIFICATIONS_READ = "/v1/guest/notifications/read";
export const GUEST_PREFERENCES = "/v1/guest/notification-preferences";
export const GUEST_PUSH = "/v1/guest/push";
export const GUEST_PUSH_SUBSCRIPTIONS = "/v1/guest/push-subscriptions";

export function guestPushSubscriptionPath(subscriptionId: string): string {
  return `${GUEST_PUSH_SUBSCRIPTIONS}/${encodeURIComponent(subscriptionId)}`;
}
