import type { Me } from "@parbe/validation";

/*
 * Where a signed-in account with no membership goes. A pending invitation is accepted by onboarding
 * (the onboarding endpoint), which sign-up does not run. One automatic attempt only: onboarding with an
 * invitation pending sets the guard cookie to the caller's user id, so a failed acceptance ends on
 * /no-access, not a loop.
 */

export const ONBOARDING_GUARD_COOKIE = "onboarding_guard";
export const ONBOARDING_GUARD_SECONDS = 10 * 60;

export function staffAccessPath(
  me: Pick<Me, "user" | "pendingInvitations">,
  guard: string | undefined,
): "/onboarding" | "/no-access" {
  return me.pendingInvitations > 0 && guard !== me.user.id ? "/onboarding" : "/no-access";
}
