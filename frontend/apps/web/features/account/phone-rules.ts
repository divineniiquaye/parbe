import { isGhanaMobile } from "@superhost/validation";

/*
 * The account's phone (UX-04, providers.md §3). SMS codes go only to Ghana mobile numbers (MTN,
 * Telecel, AT and Glo: `+233`, then 2 or 5), so anything else is refused here before a code is
 * requested. The API refuses non-Ghana numbers again on its side.
 */

export const GHANA_MOBILE_MESSAGE =
  "Use a Ghana mobile number, such as 024 123 4567 or +233 24 123 4567.";

export const ACCOUNT_PREFIXES: readonly string[] = ["+233"];

export function accountMobile(e164: string | null): string | null {
  return e164 !== null && isGhanaMobile(e164) ? e164 : null;
}
