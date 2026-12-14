import type { Membership } from "@parbe/validation";

/*
 * The active organization for one request. The `active_org` cookie wins when the caller is a member of
 * that org. Otherwise the first membership the API returned is used.
 * Pure: it reads only the memberships the API returned for this caller.
 */
export function activeMembership(
  memberships: readonly Membership[],
  cookieOrgId: string | undefined,
): Membership | undefined {
  return memberships.find((item) => item.orgId === cookieOrgId) ?? memberships[0];
}
