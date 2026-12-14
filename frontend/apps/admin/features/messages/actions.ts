"use server";

import { revalidatePath } from "next/cache";

import { type ActionResult, failure } from "@/lib/action-result";
import { actionFailure } from "@/lib/api-errors";
import { orgApi } from "@/lib/org";
import {
  type ContactMessage,
  type ContactMessageStatus,
  contactMessageStatusValues,
  uuid,
} from "@superhost/validation";

export async function setMessageStatusAction(
  id: string,
  status: ContactMessageStatus,
): Promise<ActionResult<ContactMessage>> {
  if (!uuid.safeParse(id).success) return failure("That message does not exist.");
  if (!contactMessageStatusValues.includes(status)) return failure("That status is not valid.");
  try {
    const message = await orgApi<ContactMessage>(`/v1/contact-messages/${id}`, {
      method: "PATCH",
      body: { status },
    });
    revalidatePath("/messages");
    return { ok: true, data: message };
  } catch (error) {
    return actionFailure(error);
  }
}
