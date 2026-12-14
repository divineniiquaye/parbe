"use server";

import { type ActionResult, invalidInput } from "@/lib/action-result";
import { actionFailure } from "@/lib/api-errors";
import {
  notificationFeedQueryInput,
  notificationReadInput,
  preferenceChangeInput,
  preferencesUpdateInput,
  pushSubscriptionInput,
} from "@superhost/validation";

import {
  listInbox,
  markInboxRead,
  setPreferences,
  subscribePush,
  unsubscribePush,
} from "./queries";
import type { InboxPage, Preferences, PushSubscription, ReadResult } from "./types";

/*
 * Mutations and feed reads for the staff bell, the inbox and the settings (api.md §32.6 to §32.8).
 * Each one validates its input with the shared schema, calls the API as the signed-in member, and
 * returns `{ ok, data | error }`. The API decides every row and every switch; the browser never
 * names a user.
 */

export async function loadInboxAction(input: unknown): Promise<ActionResult<InboxPage>> {
  const parsed = notificationFeedQueryInput.safeParse(input);
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const data = await listInbox({ limit: parsed.data.limit, cursor: parsed.data.cursor });
    return { ok: true, data };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function markReadAction(input: unknown): Promise<ActionResult<ReadResult>> {
  const parsed = notificationReadInput.safeParse(input);
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const data = await markInboxRead(parsed.data);
    return { ok: true, data };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function setPreferenceAction(input: unknown): Promise<ActionResult<Preferences>> {
  const parsed = preferenceChangeInput.safeParse(input);
  if (!parsed.success) return invalidInput(parsed.error);
  const body = preferencesUpdateInput.parse({ changes: [parsed.data] });
  try {
    const data = await setPreferences(body);
    return { ok: true, data };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function subscribePushAction(input: unknown): Promise<ActionResult<PushSubscription>> {
  const parsed = pushSubscriptionInput.safeParse({ subscriptionId: input });
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const data = await subscribePush(parsed.data.subscriptionId);
    return { ok: true, data };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function unsubscribePushAction(input: unknown): Promise<ActionResult<undefined>> {
  const parsed = pushSubscriptionInput.safeParse({ subscriptionId: input });
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    await unsubscribePush(parsed.data.subscriptionId);
    return { ok: true, data: undefined };
  } catch (error) {
    return actionFailure(error);
  }
}
