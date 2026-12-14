// Phone-only guests get a placeholder address under the reserved `.invalid` TLD
// (data-model.md §9.1). Nothing is ever mailed to it, and invitations never match it.

import { randomBytes } from "node:crypto";

const PLACEHOLDER_DOMAIN = "@phone.ebaar.invalid";

export function placeholderEmail(): string {
  return `phone-${randomBytes(8).toString("hex")}${PLACEHOLDER_DOMAIN}`;
}

export function isPlaceholderEmail(email: string): boolean {
  return email.trim().toLowerCase().endsWith(PLACEHOLDER_DOMAIN);
}
