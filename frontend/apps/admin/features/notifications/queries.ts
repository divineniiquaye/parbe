import "server-only";
import { orgApi } from "@/lib/org";
import type { NotificationReadInput, PreferencesUpdateInput } from "@superhost/validation";

import type { InboxPage, Preferences, PushPanel, PushSubscription, ReadResult } from "./types";

/*
 * Staff notification routes (api.md §32.6 to §32.8). Every call goes through `orgApi`, so the active
 * org travels as X-Org-Id and the API scopes each row to the caller. No user id is sent: the API
 * reads the member from the token.
 */

export function listInbox(query: { limit?: number; cursor?: string }): Promise<InboxPage> {
  return orgApi<InboxPage>("/v1/notifications/inbox", { query });
}

export function markInboxRead(input: NotificationReadInput): Promise<ReadResult> {
  return orgApi<ReadResult>("/v1/notifications/inbox/read", { method: "POST", body: input });
}

export function getPushPanel(): Promise<PushPanel> {
  return orgApi<PushPanel>("/v1/notifications/push");
}

export function getPreferences(): Promise<Preferences> {
  return orgApi<Preferences>("/v1/notifications/preferences");
}

export function setPreferences(input: PreferencesUpdateInput): Promise<Preferences> {
  return orgApi<Preferences>("/v1/notifications/preferences", { method: "PUT", body: input });
}

export function subscribePush(subscriptionId: string): Promise<PushSubscription> {
  return orgApi<PushSubscription>("/v1/notifications/push-subscriptions", {
    method: "POST",
    body: { subscriptionId },
  });
}

export function unsubscribePush(subscriptionId: string): Promise<void> {
  return orgApi<void>(
    `/v1/notifications/push-subscriptions/${encodeURIComponent(subscriptionId)}`,
    { method: "DELETE" },
  );
}
