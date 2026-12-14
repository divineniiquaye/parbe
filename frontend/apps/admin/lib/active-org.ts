import type { Membership } from "@superhost/validation";

/*
 * The active organization for one request. The `sh_org` cookie wins when the caller is a member of
 * that org. Otherwise the first non-personal membership is used, the same choice onboarding makes
 * (development-plan §4), and the personal org only when it is the sole membership.
 * Pure: it reads only the memberships the API returned for this caller.
 */
export function activeMembership(
  memberships: readonly Membership[],
  cookieOrgId: string | undefined,
): Membership | undefined {
  return (
    memberships.find((item) => item.orgId === cookieOrgId) ??
    memberships.find((item) => !item.isPersonal) ??
    memberships[0]
  );
}
