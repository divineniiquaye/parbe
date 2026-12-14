/*
 * The two refusals the answer endpoints (api.md §17.1) have (`422`): an expired hold and a request
 * that is no longer tentative. They become plain sentences; the API's rule code never reaches a
 * screen. Any other failure is left to the shared error mapping.
 */

export const HOLD_EXPIRED_MESSAGE =
  "The hold on this request has expired. The guest can send a new request.";
export const ALREADY_ANSWERED_MESSAGE =
  "This request was already answered, or it is no longer waiting.";

export function describeRequestError(
  status: number,
  details: Record<string, unknown> | undefined,
): string | null {
  if (status !== 422) return null;
  const rule = typeof details?.rule === "string" ? details.rule : "";
  if (rule === "hold_expired") return HOLD_EXPIRED_MESSAGE;
  if (rule === "invalid_transition") return ALREADY_ANSWERED_MESSAGE;
  return null;
}
