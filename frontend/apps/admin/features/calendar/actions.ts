"use server";

import { revalidatePath } from "next/cache";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { actionFailure } from "@/lib/api-errors";
import { orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import { type Block, blockInput, type Reservation, uuid } from "@superhost/validation";

/* Calendar mutations and the one read the sheet needs when a bar is clicked. Manual blocks only:
 * imported blocks are read-only (422 ical_managed). */

export async function createBlockAction(
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  const parsed = blockInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    const block = await orgApi<Block>("/v1/blocks", { method: "POST", body: parsed.data });
    revalidatePath("/calendar");
    return { ok: true, data: { id: block.id } };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function deleteBlockAction(id: string): Promise<ActionResult> {
  if (!uuid.safeParse(id).success) return failure("That block does not exist.");

  try {
    await orgApi<void>(`/v1/blocks/${id}`, { method: "DELETE" });
    revalidatePath("/calendar");
    return { ok: true, data: undefined };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function getReservationAction(id: string): Promise<ActionResult<Reservation>> {
  if (!uuid.safeParse(id).success) return failure("That stay does not exist.");

  try {
    return { ok: true, data: await orgApi<Reservation>(`/v1/reservations/${id}`) };
  } catch (error) {
    return actionFailure(error);
  }
}
