"use server";

import { revalidatePath } from "next/cache";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { ApiError } from "@/lib/api";
import { actionFailure } from "@/lib/api-errors";
import { orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import {
  invitationInput,
  type InvitationResendResult,
  type InviteOutcome,
  type Member,
  memberPatch,
  uuid,
} from "@superhost/validation";

import { describeResendError } from "./invitation-email";

/* Team mutations (api.md §3). The API decides who may change what; these only shape the input. */

function isTimeout(error: unknown): boolean {
  return error instanceof Error && error.name === "TimeoutError";
}

export async function changeMemberRoleAction(
  memberId: string,
  role: string,
): Promise<ActionResult<Member>> {
  if (!uuid.safeParse(memberId).success) return failure("That member does not exist.");
  const parsed = memberPatch.safeParse({ role });
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const member = await orgApi<Member>(`/v1/org/members/${memberId}`, {
      method: "PATCH",
      body: parsed.data,
    });
    revalidatePath("/team");
    return { ok: true, data: member };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function removeMemberAction(memberId: string): Promise<ActionResult> {
  if (!uuid.safeParse(memberId).success) return failure("That member does not exist.");
  try {
    await orgApi<void>(`/v1/org/members/${memberId}`, { method: "DELETE" });
    revalidatePath("/team");
    return { ok: true, data: undefined };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function inviteMemberAction(
  _previous: ActionResult<InviteOutcome> | null,
  formData: FormData,
): Promise<ActionResult<InviteOutcome>> {
  const parsed = invitationInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const result = await orgApi<InviteOutcome>("/v1/org/invitations", {
      method: "POST",
      body: parsed.data,
    });
    revalidatePath("/team");
    return { ok: true, data: result };
  } catch (error) {
    // The email goes out inside the request, so a slow provider can outlast the wait for the API.
    if (isTimeout(error)) {
      revalidatePath("/team");
      return failure("The API did not answer in time. Check the pending invitations.");
    }
    if (error instanceof ApiError && error.status === 409) {
      return failure("That person is already on the team, or already has a pending invitation.");
    }
    return actionFailure(error);
  }
}

export async function resendInvitationAction(
  invitationId: string,
): Promise<ActionResult<InvitationResendResult>> {
  if (!uuid.safeParse(invitationId).success) return failure("That invitation does not exist.");
  try {
    const result = await orgApi<InvitationResendResult>(
      `/v1/org/invitations/${invitationId}/resend`,
      { method: "POST" },
    );
    return { ok: true, data: result };
  } catch (error) {
    if (error instanceof ApiError) {
      // Accepted or revoked since the page loaded: refresh the list.
      if (error.status === 404 || error.status === 422) revalidatePath("/team");
      const message = describeResendError(error);
      if (message) return failure(message);
    }
    if (isTimeout(error)) {
      return failure("The API did not answer in time. The message may still have been sent.");
    }
    return actionFailure(error);
  }
}

export async function revokeInvitationAction(invitationId: string): Promise<ActionResult> {
  if (!uuid.safeParse(invitationId).success) return failure("That invitation does not exist.");
  try {
    await orgApi<void>(`/v1/org/invitations/${invitationId}`, { method: "DELETE" });
    revalidatePath("/team");
    return { ok: true, data: undefined };
  } catch (error) {
    return actionFailure(error);
  }
}
