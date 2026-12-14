import type { Me } from "@superhost/validation";

/*
 * Where a signed-in account with no membership goes. A pending invitation is accepted by onboarding
 * (api.md §2), which sign-up on the website never ran. One automatic attempt only: onboarding with an
 * invitation pending sets the guard cookie to the caller's user id, so a failed acceptance ends on
 * /no-access, not a loop.
 */

export const ONBOARDING_GUARD_COOKIE = "sh_onboarded";
export const ONBOARDING_GUARD_SECONDS = 10 * 60;

export function staffAccessPath(
  me: Pick<Me, "user" | "pendingInvitations">,
  guard: string | undefined,
): "/onboarding" | "/no-access" {
  return me.pendingInvitations > 0 && guard !== me.user.id ? "/onboarding" : "/no-access";
}
