/*
 * The guest refusals that need a sentence of their own (api.md §22.2, data-model.md §10.3), kept
 * apart from the API call so they are unit-tested. A null answer means the shared `actionFailure`
 * mapping handles the error.
 */

export const ACTIVE_RESTRICTION_MESSAGE =
  "This guest already has an active restriction. Lift it first.";
export const STAFF_MEMBER_MESSAGE = "This person is a member of the team and cannot be restricted.";
export const ALREADY_LIFTED_MESSAGE = "This restriction has already been lifted.";
export const UNKNOWN_GUEST_MESSAGE = "That guest no longer exists, or you cannot see it.";

export function guestRefusalMessage(status: number, rule: string | undefined): string | null {
  if (status === 409) return ACTIVE_RESTRICTION_MESSAGE;
  if (status === 422 && rule === "staff_member") return STAFF_MEMBER_MESSAGE;
  if (status === 422 && rule === "invalid_transition") return ALREADY_LIFTED_MESSAGE;
  if (status === 404) return UNKNOWN_GUEST_MESSAGE;
  return null;
}
