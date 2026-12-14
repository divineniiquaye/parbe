"use server";

import { revalidatePath } from "next/cache";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { actionFailure } from "@/lib/api-errors";
import { orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import {
  type IcalSyncResult,
  type Listing,
  listingInput,
  listingPatch,
  uuid,
} from "@superhost/validation";

/* Listing mutations and iCal sync (api.md §5). */

export async function createListingAction(
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  const parsed = listingInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    const created = await orgApi<Listing>("/v1/listings", { method: "POST", body: parsed.data });
    revalidatePath("/listings");
    revalidatePath(`/properties/${created.propertyId}`);
    return { ok: true, data: { id: created.id } };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function updateListingAction(
  id: string,
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  if (!uuid.safeParse(id).success) return failure("That listing does not exist.");
  const parsed = listingPatch.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    await orgApi<Listing>(`/v1/listings/${id}`, { method: "PATCH", body: parsed.data });
    revalidatePath("/listings");
    revalidatePath(`/listings/${id}`);
    return { ok: true, data: { id } };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function deleteListingAction(id: string): Promise<ActionResult> {
  if (!uuid.safeParse(id).success) return failure("That listing does not exist.");

  try {
    await orgApi<void>(`/v1/listings/${id}`, { method: "DELETE" });
    revalidatePath("/listings");
    return { ok: true, data: undefined };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function syncIcalAction(id: string): Promise<ActionResult<IcalSyncResult>> {
  if (!uuid.safeParse(id).success) return failure("That listing does not exist.");

  try {
    const result = await orgApi<IcalSyncResult>(`/v1/listings/${id}/ical/sync`, {
      method: "POST",
      body: {},
    });
    revalidatePath(`/listings/${id}`);
    revalidatePath("/calendar");
    return { ok: true, data: result };
  } catch (error) {
    // The sync records its failure on the listing, so the panel must re-read it either way.
    revalidatePath(`/listings/${id}`);
    revalidatePath("/calendar");
    return actionFailure(error);
  }
}

export async function rotateExportTokenAction(id: string): Promise<ActionResult> {
  if (!uuid.safeParse(id).success) return failure("That listing does not exist.");

  try {
    await orgApi<Listing>(`/v1/listings/${id}/ical/rotate-token`, { method: "POST", body: {} });
    revalidatePath(`/listings/${id}`);
    return { ok: true, data: undefined };
  } catch (error) {
    return actionFailure(error);
  }
}
