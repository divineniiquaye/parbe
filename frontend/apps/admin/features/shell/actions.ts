"use server";

import { redirect } from "next/navigation";

import { type ActionResult, failure } from "@/lib/action-result";
import { api, ApiError } from "@/lib/api";
import { safeAdminNext } from "@/lib/next-path";
import { getMe, setActiveOrgCookie, setOnboardingGuardCookie } from "@/lib/org";
import type { OnboardingResult } from "@superhost/validation";

export async function switchOrgAction(orgId: string): Promise<ActionResult> {
  const me = await getMe();
  if (!me.memberships.some((membership) => membership.orgId === orgId)) {
    return failure("You are not a member of that organization.");
  }
  await setActiveOrgCookie(orgId);
  return { ok: true, data: undefined };
}

export async function completeOnboardingAction(next?: string): Promise<ActionResult> {
  let result: OnboardingResult;
  try {
    const me = await getMe();
    // Counted before the call, so a failed acceptance is not repeated automatically either.
    if (me.pendingInvitations > 0) await setOnboardingGuardCookie(me.user.id);
    result = await api<OnboardingResult>("/v1/onboarding", { method: "POST", body: {} });
  } catch (error) {
    if (error instanceof ApiError)
      return failure("We could not check your invitations. Try again.");
    throw error;
  }

  const membership = result.memberships.find((item) => !item.isPersonal) ?? result.memberships[0];
  if (!membership) redirect("/no-access");

  await setActiveOrgCookie(membership.orgId);
  redirect(safeAdminNext(next));
}
