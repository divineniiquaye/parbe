"use server";

import { revalidatePath } from "next/cache";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { ApiError } from "@/lib/api";
import { actionFailure } from "@/lib/api-errors";
import { todayIn } from "@/lib/dates";
import { getOrg, orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import { guestKey, guestLiftInput, guestRestrictionInputFor, uuid } from "@superhost/validation";

import { guestRefusalMessage, UNKNOWN_GUEST_MESSAGE } from "./refusal";
import type { Restriction, RestrictionCreated } from "./types";

/*
 * Restriction writes (api.md §22.2). The dialog posts a JSON `payload`; each action checks the
 * key and body again before the API sees them. Both writes audit in the API and refresh the guest
 * list, the guest page and the stays that now carry the restriction.
 */

function guestFailure(error: unknown): ActionResult<never> {
  if (!(error instanceof ApiError)) throw error;
  const rule = typeof error.details?.rule === "string" ? error.details.rule : undefined;
  const message = guestRefusalMessage(error.status, rule);
  return message ? failure(message) : actionFailure(error);
}

function refreshGuest(key: string): void {
  revalidatePath("/guests");
  revalidatePath(`/guests/${key}`);
  revalidatePath("/reservations");
  revalidatePath("/dashboard");
}

export async function restrictGuestAction(
  key: string,
  _previous: ActionResult<RestrictionCreated> | null,
  formData: FormData,
): Promise<ActionResult<RestrictionCreated>> {
  if (!guestKey.safeParse(key).success) return failure(UNKNOWN_GUEST_MESSAGE);

  const org = await getOrg();
  const parsed = guestRestrictionInputFor(todayIn(org.timezone)).safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    const created = await orgApi<RestrictionCreated>(`/v1/guests/${key}/restrictions`, {
      method: "POST",
      body: parsed.data,
    });
    refreshGuest(key);
    return { ok: true, data: created };
  } catch (error) {
    return guestFailure(error);
  }
}

export async function liftGuestRestrictionAction(
  key: string,
  restrictionId: string,
  _previous: ActionResult<Restriction> | null,
  formData: FormData,
): Promise<ActionResult<Restriction>> {
  if (!guestKey.safeParse(key).success) return failure(UNKNOWN_GUEST_MESSAGE);
  if (!uuid.safeParse(restrictionId).success) {
    return failure("That restriction no longer exists, or you cannot see it.");
  }
  const parsed = guestLiftInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    const restriction = await orgApi<Restriction>(
      `/v1/guests/${key}/restrictions/${restrictionId}/lift`,
      { method: "POST", body: parsed.data },
    );
    refreshGuest(key);
    return { ok: true, data: restriction };
  } catch (error) {
    return guestFailure(error);
  }
}
