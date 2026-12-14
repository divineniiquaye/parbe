import type { NotificationTopic, PreferenceChannel } from "@superhost/validation";

import type { Preferences, PreferenceTopic } from "./types.ts";

/*
 * "What we send you" for a guest (design-tokens.md §9.5; api.md §32.1, §32.7). One cell per topic and
 * channel: on, off, locked (always on, not switchable) or absent (never sent to this guest, a dash).
 */

export const CHANNEL_ORDER: readonly PreferenceChannel[] = ["email", "sms", "push"];

export const CHANNEL_LABEL: Record<PreferenceChannel, string> = {
  email: "Email",
  sms: "Text message",
  push: "Browser",
};

export const TOPIC_LABEL: Record<NotificationTopic, string> = {
  bookings: "Bookings",
  payments: "Payments",
  reviews: "Reviews",
  chat: "Chat",
  account: "Account",
};

export const PREFERENCES_NOTE =
  "Sign-in codes and booking emails are always sent. Text messages go only to a verified phone number.";

export type CellState = "on" | "off" | "locked" | "absent";

export interface Cell {
  state: CellState;
  enabled: boolean;
}

export function cellFor(topic: PreferenceTopic, channel: PreferenceChannel): Cell {
  const pair = topic.channels[channel];
  if (!pair) return { state: "absent", enabled: false };
  if (pair.locked) return { state: "locked", enabled: true };
  return { state: pair.enabled ? "on" : "off", enabled: pair.enabled };
}

export interface PreferenceChange {
  topic: NotificationTopic;
  channel: PreferenceChannel;
  enabled: boolean;
}

export function applyChange(preferences: Preferences, change: PreferenceChange): Preferences {
  return {
    ...preferences,
    topics: preferences.topics.map((topic) => {
      if (topic.topic !== change.topic) return topic;
      const pair = topic.channels[change.channel];
      if (!pair || pair.locked) return topic;
      return {
        ...topic,
        channels: { ...topic.channels, [change.channel]: { ...pair, enabled: change.enabled } },
      };
    }),
  };
}
