// Relative, not "@/": the node test runner loads this file without the app's path aliases.
import type { StaffRole } from "../../lib/roles.ts";

/*
 * Who sees Bills & repairs and who may change them (data-model.md §13.3, design-tokens.md §10.1).
 * Owners, admins and managers see the tab and add or edit an expense; only owners and admins
 * delete one. Cleaners, maintenance and support get the forbidden state. The API refuses the same
 * calls again, so this only decides what the screen shows.
 */

export const BILLS_FORBIDDEN_MESSAGE = "Bills and repairs are for owners, admins and managers.";

const BILLS_ROLES: ReadonlySet<StaffRole> = new Set<StaffRole>(["owner", "admin", "manager"]);
const DELETE_ROLES: ReadonlySet<StaffRole> = new Set<StaffRole>(["owner", "admin"]);

export function canSeeBills(role: StaffRole): boolean {
  return BILLS_ROLES.has(role);
}

export function canWriteExpenses(role: StaffRole): boolean {
  return BILLS_ROLES.has(role);
}

export function canDeleteExpense(role: StaffRole): boolean {
  return DELETE_ROLES.has(role);
}
