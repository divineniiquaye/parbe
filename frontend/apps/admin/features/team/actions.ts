"use server";

import { revalidatePath } from "next/cache";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { ApiError } from "@/lib/api";
import { actionFailure } from "@/lib/api-errors";
import { orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import {
  type Invitation,
  invitationInput,
  type Member,
  memberPatch,
  uuid,
} from "@parbe/validation";

/* Team mutations. The API decides who may change what; these only shape the input. */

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
  _previous: ActionResult<Invitation> | null,
  formData: FormData,
): Promise<ActionResult<Invitation>> {
  const parsed = invitationInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const invitation = await orgApi<Invitation>("/v1/org/invitations", {
      method: "POST",
      body: parsed.data,
    });
    revalidatePath("/team");
    return { ok: true, data: invitation };
  } catch (error) {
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
