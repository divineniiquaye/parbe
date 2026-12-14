import type { NotificationTopic, PreferenceChannel } from "@superhost/validation";

/*
 * Response shapes of the guest notification routes (api.md §32.6 to §32.8, §32.10), in camelCase.
 * Requests are validated by `@superhost/validation`; these describe what the API sends back.
 */

export interface InAppNotification {
  id: string;
  event: string;
  title: string;
  body: string;
  linkPath: string | null;
  createdAt: string;
  readAt: string | null;
}

export interface FeedPage {
  data: InAppNotification[];
  nextCursor: string | null;
  unreadCount: number;
}

export interface ReadResult {
  unreadCount: number;
}

export interface ChannelState {
  enabled: boolean;
  locked: boolean;
}

export interface PreferenceTopic {
  topic: NotificationTopic;
  channels: Partial<Record<PreferenceChannel, ChannelState>>;
}

export interface Preferences {
  audience: "guest" | "staff";
  topics: PreferenceTopic[];
}

export interface PushStatus {
  available: boolean;
  appId: string | null;
  active: number;
}

export interface PushSubscription {
  id: string;
  subscriptionId: string;
  createdAt: string;
  lastSeenAt: string;
}

export interface PushPanel {
  status: PushStatus;
  subscriptions: PushSubscription[];
}

export type ActionResult<T> = { ok: true; data: T } | { ok: false; error: string };
