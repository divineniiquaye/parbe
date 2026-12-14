import type { MemberRole } from "@superhost/validation";

/*
 * Role helpers for screens (data-model.md §7, §10.8, api.md §21.1). These only shape the UI; the
 * API enforces every rule again on each request. Each helper takes the role and nothing else, so
 * the screens never guess a role from anywhere but the org context.
 */

export type StaffRole = MemberRole;

export const ALL_ROLES: readonly StaffRole[] = [
  "owner",
  "admin",
  "manager",
  "support",
  "cleaner",
  "maintenance",
];

export const MANAGER_ROLES: readonly StaffRole[] = ["owner", "admin", "manager"];

export const OPERATOR_ROLES: readonly StaffRole[] = [...MANAGER_ROLES, "support"];

export const CHAT_ROLES: readonly StaffRole[] = OPERATOR_ROLES;

export const REVIEW_ROLES: readonly StaffRole[] = OPERATOR_ROLES;

export const MESSAGE_ROLES: readonly StaffRole[] = OPERATOR_ROLES;

export const GUEST_ROLES: readonly StaffRole[] = MANAGER_ROLES;

export const CLEANING_ROLES: readonly StaffRole[] = ["owner", "admin", "manager", "cleaner"];

export const ROLE_LABEL: Record<StaffRole, string> = {
  owner: "Owner",
  admin: "Admin",
  manager: "Manager",
  support: "Support",
  cleaner: "Cleaner",
  maintenance: "Maintenance",
};

export function isOwner(role: StaffRole): boolean {
  return role === "owner";
}

export function canManage(role: StaffRole): boolean {
  return MANAGER_ROLES.includes(role);
}

export function canOperateStays(role: StaffRole): boolean {
  return OPERATOR_ROLES.includes(role);
}

export function canEditTeam(role: StaffRole): boolean {
  return role === "owner" || role === "admin";
}

export function canSeeGuests(role: StaffRole): boolean {
  return GUEST_ROLES.includes(role);
}

export function canSeeChat(role: StaffRole): boolean {
  return CHAT_ROLES.includes(role);
}

export function canSeeReviews(role: StaffRole): boolean {
  return REVIEW_ROLES.includes(role);
}

export function canSeeMessages(role: StaffRole): boolean {
  return MESSAGE_ROLES.includes(role);
}

export function canSeeAnalytics(role: StaffRole): boolean {
  return MANAGER_ROLES.includes(role);
}

export function canSeeCleaning(role: StaffRole): boolean {
  return CLEANING_ROLES.includes(role);
}

export function canWorkAssignedTickets(role: StaffRole): boolean {
  return role === "maintenance";
}

export function canUploadFiles(role: StaffRole): boolean {
  return role !== "support";
}

export function canManageExperiences(role: StaffRole): boolean {
  return canManage(role);
}
