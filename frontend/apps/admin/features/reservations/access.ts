/*
 * Who sees the read-only payments card (api.md §29): owners, admins, managers and support. Cleaners
 * and maintenance are refused by the API and never see the card. Kept as plain strings with no
 * imports so the node tests cover the whole matrix without the app's path aliases.
 */
const PAYMENT_ROLES = new Set(["owner", "admin", "manager", "support"]);

export function canSeePayments(role: string): boolean {
  return PAYMENT_ROLES.has(role);
}

export const PAYMENTS_FORBIDDEN_MESSAGE =
  "Only owners, admins, managers and support can see this stay's payments.";
