import { z } from "zod";

import { pageQuery, uuid } from "./common.ts";

/*
 * The in-app feed, the preferences and the push subscriptions (api.md §32.6 to §32.8, providers.md §11.5 and §14).
 * Each schema mirrors the Rust request body: unknown keys are refused, the topic and channel lists are the ones of
 * §32.1 (a topic or channel the caller may not set is refused by the API, not here, because the list depends on the
 * caller's role), and the limits are the API's. A subscription id is a OneSignal subscription id, a uuid.
 */

export const NOTIFICATION_READ_IDS_MAX = 100;
export const PREFERENCE_CHANGES_MAX = 30;

export const notificationTopicValues = [
  "bookings",
  "payments",
  "reviews",
  "chat",
  "account",
] as const;
export const notificationTopic = z.enum(notificationTopicValues);
export type NotificationTopic = z.infer<typeof notificationTopic>;

export const preferenceChannelValues = ["email", "sms", "push"] as const;
export const preferenceChannel = z.enum(preferenceChannelValues);
export type PreferenceChannel = z.infer<typeof preferenceChannel>;

export const notificationFeedQueryInput = pageQuery.extend({
  unread: z.boolean().optional(),
});
export type NotificationFeedQueryInput = z.infer<typeof notificationFeedQueryInput>;

export const notificationReadInput = z.union([
  z.strictObject({ ids: z.array(uuid).min(1).max(NOTIFICATION_READ_IDS_MAX) }),
  z.strictObject({ all: z.literal(true) }),
]);
export type NotificationReadInput = z.infer<typeof notificationReadInput>;

export const preferenceChangeInput = z.strictObject({
  topic: notificationTopic,
  channel: preferenceChannel,
  enabled: z.boolean(),
});
export type PreferenceChangeInput = z.infer<typeof preferenceChangeInput>;

export const preferencesUpdateInput = z.strictObject({
  changes: z.array(preferenceChangeInput).min(1).max(PREFERENCE_CHANGES_MAX),
});
export type PreferencesUpdateInput = z.infer<typeof preferencesUpdateInput>;

export const pushSubscriptionInput = z.strictObject({
  subscriptionId: uuid,
});
export type PushSubscriptionInput = z.infer<typeof pushSubscriptionInput>;
