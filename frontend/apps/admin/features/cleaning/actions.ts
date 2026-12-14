"use server";

import { revalidatePath } from "next/cache";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { ApiError } from "@/lib/api";
import { actionFailure } from "@/lib/api-errors";
import { orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import {
  cleaningItemPatch,
  cleaningStatusInput,
  type CleaningTask,
  cleaningTaskInput,
  cleaningTaskPatch,
  type Ticket,
  ticketInput,
  uuid,
} from "@superhost/validation";

/* Cleaning mutations (api.md §9). Status and checklist moves are checked by the API per role. */

export async function createCleaningTaskAction(
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  const parsed = cleaningTaskInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const task = await orgApi<CleaningTask>("/v1/cleaning-tasks", {
      method: "POST",
      body: parsed.data,
    });
    revalidatePath("/cleaning");
    return { ok: true, data: { id: task.id } };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function setCleaningStatusAction(
  id: string,
  status: "scheduled" | "in_progress" | "done" | "issue",
  issueNote?: string,
): Promise<ActionResult<CleaningTask>> {
  if (!uuid.safeParse(id).success) return failure("That task does not exist.");
  const parsed = cleaningStatusInput.safeParse({ status, issueNote: issueNote ?? undefined });
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const task = await orgApi<CleaningTask>(`/v1/cleaning-tasks/${id}/status`, {
      method: "POST",
      body: parsed.data,
    });
    revalidatePath("/cleaning");
    revalidatePath(`/cleaning/${id}`);
    revalidatePath("/dashboard");
    return { ok: true, data: task };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function setChecklistItemAction(
  taskId: string,
  itemId: string,
  done: boolean,
): Promise<ActionResult<CleaningTask>> {
  if (!uuid.safeParse(taskId).success || !uuid.safeParse(itemId).success) {
    return failure("That checklist item does not exist.");
  }
  const parsed = cleaningItemPatch.safeParse({ done });
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const task = await orgApi<CleaningTask>(`/v1/cleaning-tasks/${taskId}/items/${itemId}`, {
      method: "PATCH",
      body: parsed.data,
    });
    revalidatePath(`/cleaning/${taskId}`);
    return { ok: true, data: task };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function assignCleaningTaskAction(
  id: string,
  _previous: ActionResult | null,
  formData: FormData,
): Promise<ActionResult> {
  if (!uuid.safeParse(id).success) return failure("That task does not exist.");
  const parsed = cleaningTaskPatch.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    await orgApi<CleaningTask>(`/v1/cleaning-tasks/${id}`, { method: "PATCH", body: parsed.data });
    revalidatePath("/cleaning");
    revalidatePath(`/cleaning/${id}`);
    return { ok: true, data: undefined };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function reportCleaningIssueAction(
  taskId: string,
  note: string,
): Promise<ActionResult<{ ticketId: string }>> {
  if (!uuid.safeParse(taskId).success) return failure("That task does not exist.");
  const statusBody = cleaningStatusInput.safeParse({ status: "issue", issueNote: note.trim() });
  if (!statusBody.success) return invalidInput(statusBody.error);

  try {
    const task = await orgApi<CleaningTask>(`/v1/cleaning-tasks/${taskId}`);
    if (task.status !== "issue") {
      await orgApi<CleaningTask>(`/v1/cleaning-tasks/${taskId}/status`, {
        method: "POST",
        body: statusBody.data,
      });
    }

    const ticketBody = ticketInput.safeParse({
      propertyId: task.property.id,
      title: `Issue at ${task.property.name}`.slice(0, 200),
      description: statusBody.data.issueNote,
      priority: "medium",
      cleaningTaskId: taskId,
    });
    if (!ticketBody.success) return invalidInput(ticketBody.error);

    let ticket: Ticket;
    try {
      ticket = await orgApi<Ticket>("/v1/maintenance-tickets", {
        method: "POST",
        body: ticketBody.data,
      });
    } catch (error) {
      if (!(error instanceof ApiError)) throw error;
      // No revalidation here: the dialog stays open with this message, and "Report issue" retries the ticket.
      return failure(
        "The issue is recorded, but its maintenance ticket was not created. Try again to open it.",
      );
    }

    revalidatePath("/cleaning");
    revalidatePath(`/cleaning/${taskId}`);
    revalidatePath("/maintenance");
    return { ok: true, data: { ticketId: ticket.id } };
  } catch (error) {
    return actionFailure(error);
  }
}
