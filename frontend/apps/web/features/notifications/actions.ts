"use server";

import {
  notificationFeedQueryInput,
  notificationReadInput,
  preferenceChangeInput,
  preferencesUpdateInput,
  pushSubscriptionInput,
} from "@superhost/validation";

import {
  GUEST_NOTIFICATIONS,
  GUEST_NOTIFICATIONS_READ,
  GUEST_PREFERENCES,
  GUEST_PUSH,
  GUEST_PUSH_SUBSCRIPTIONS,
  guestPushSubscriptionPath,
} from "./routes.ts";
import { failureMessage, guestCall } from "./server.ts";
import type {
  ActionResult,
  FeedPage,
  Preferences,
  PushPanel,
  PushStatus,
  PushSubscription,
  ReadResult,
} from "./types.ts";

/*
 * Mutations and feed reads for the guest's bell, notifications page and browser push (api.md §32.6 to
 * §32.8). Each one validates its input with the shared schema, calls the API as the signed-in guest
 * and returns `{ ok, data | error }`. The API decides every row and every switch; the browser never
 * names a user, and the input schemas refuse any key they do not list.
 */

const INVALID = "Check the details and try again.";

export async function loadFeedAction(input: unknown): Promise<ActionResult<FeedPage>> {
  const parsed = notificationFeedQueryInput.safeParse(input);
  if (!parsed.success) return { ok: false, error: INVALID };
  try {
    const data = await guestCall<FeedPage>(GUEST_NOTIFICATIONS, {
      query: { limit: parsed.data.limit, cursor: parsed.data.cursor, unread: parsed.data.unread },
    });
    return { ok: true, data };
  } catch (error) {
    return { ok: false, error: failureMessage(error) };
  }
}

export async function markReadAction(input: unknown): Promise<ActionResult<ReadResult>> {
  const parsed = notificationReadInput.safeParse(input);
  if (!parsed.success) return { ok: false, error: INVALID };
  try {
    const data = await guestCall<ReadResult>(GUEST_NOTIFICATIONS_READ, {
      method: "POST",
      body: parsed.data,
    });
    return { ok: true, data };
  } catch (error) {
    return { ok: false, error: failureMessage(error) };
  }
}

export async function setPreferenceAction(input: unknown): Promise<ActionResult<Preferences>> {
  const parsed = preferenceChangeInput.safeParse(input);
  if (!parsed.success) return { ok: false, error: INVALID };
  const body = preferencesUpdateInput.parse({ changes: [parsed.data] });
  try {
    const data = await guestCall<Preferences>(GUEST_PREFERENCES, { method: "PUT", body });
    return { ok: true, data };
  } catch (error) {
    return { ok: false, error: failureMessage(error) };
  }
}

export async function pushStatusAction(): Promise<ActionResult<PushStatus>> {
  try {
    const panel = await guestCall<PushPanel>(GUEST_PUSH);
    return { ok: true, data: panel.status };
  } catch (error) {
    return { ok: false, error: failureMessage(error) };
  }
}

export async function subscribePushAction(input: unknown): Promise<ActionResult<PushSubscription>> {
  const parsed = pushSubscriptionInput.safeParse({ subscriptionId: input });
  if (!parsed.success) return { ok: false, error: INVALID };
  try {
    const data = await guestCall<PushSubscription>(GUEST_PUSH_SUBSCRIPTIONS, {
      method: "POST",
      body: { subscriptionId: parsed.data.subscriptionId },
    });
    return { ok: true, data };
  } catch (error) {
    return { ok: false, error: failureMessage(error) };
  }
}

export async function unsubscribePushAction(input: unknown): Promise<ActionResult<undefined>> {
  const parsed = pushSubscriptionInput.safeParse({ subscriptionId: input });
  if (!parsed.success) return { ok: false, error: INVALID };
  try {
    await guestCall<void>(guestPushSubscriptionPath(parsed.data.subscriptionId), {
      method: "DELETE",
    });
    return { ok: true, data: undefined };
  } catch (error) {
    return { ok: false, error: failureMessage(error) };
  }
}
