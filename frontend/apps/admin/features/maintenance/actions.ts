"use server";

import { revalidatePath } from "next/cache";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { actionFailure } from "@/lib/api-errors";
import { orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import { commentInput, type Ticket, ticketInput, ticketPatch, uuid } from "@superhost/validation";

/*
 * Ticket mutations (api.md §10). Each action checks its input shape, calls the API for the active
 * org, and maps errors to a message. The API decides which fields each role may change.
 */

export async function createTicketAction(
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  const parsed = ticketInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const ticket = await orgApi<Ticket>("/v1/maintenance-tickets", {
      method: "POST",
      body: parsed.data,
    });
    revalidatePath("/maintenance");
    revalidatePath("/dashboard");
    return { ok: true, data: { id: ticket.id } };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function updateTicketAction(
  id: string,
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  if (!uuid.safeParse(id).success) return failure("That ticket does not exist.");
  const parsed = ticketPatch.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    await orgApi<Ticket>(`/v1/maintenance-tickets/${id}`, { method: "PATCH", body: parsed.data });
    revalidatePath("/maintenance");
    revalidatePath(`/maintenance/${id}`);
    revalidatePath("/dashboard");
    return { ok: true, data: { id } };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function addCommentAction(
  ticketId: string,
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  if (!uuid.safeParse(ticketId).success) return failure("That ticket does not exist.");
  const parsed = commentInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const comment = await orgApi<{ id: string }>(`/v1/maintenance-tickets/${ticketId}/comments`, {
      method: "POST",
      body: parsed.data,
    });
    revalidatePath(`/maintenance/${ticketId}`);
    return { ok: true, data: { id: comment.id } };
  } catch (error) {
    return actionFailure(error);
  }
}
