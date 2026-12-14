import type { MemberRole } from "@parbe/validation";

/*
 * Role helpers for screens. They only shape the UI: the API checks every rule again on each request.
 * Each helper takes the role and nothing else, so screens never guess a role from anywhere but the
 * org context.
 */

export type StaffRole = MemberRole;

export const ALL_ROLES: readonly StaffRole[] = ["owner", "admin", "member"];

export const ROLE_LABEL: Record<StaffRole, string> = {
  owner: "Owner",
  admin: "Admin",
  member: "Member",
};

// Owners and admins run the team and read the audit log; members read the org.
export const TEAM_ROLES: readonly StaffRole[] = ["owner", "admin"];

// Opens the team, audit log and organization settings pages.
export function canManage(role: StaffRole): boolean {
  return TEAM_ROLES.includes(role);
}

// Changes members and invitations. Which role may change which role is decided per row in the UI and again by the API.
export function canEditTeam(role: StaffRole): boolean {
  return TEAM_ROLES.includes(role);
}

// Only an owner changes the org's own settings and grants owner or admin roles.
export function isOwner(role: StaffRole): boolean {
  return role === "owner";
}
