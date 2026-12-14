/*
 * The review moderation refusals that need a sentence of their own (api.md §25.1,
 * data-model.md §10.4 rule 8), kept apart from the API call so they are unit-tested. A null answer
 * means the shared `actionFailure` mapping handles the error. No message ever shows a code.
 */

export const ALREADY_HIDDEN_MESSAGE = "This review is already hidden.";
export const ALREADY_PUBLISHED_MESSAGE = "This review is already published.";
export const UNKNOWN_REVIEW_MESSAGE = "That review no longer exists, or you cannot see it.";

export type ReviewModeration = "hide" | "unhide";

export function reviewRefusalMessage(
  status: number,
  rule: string | undefined,
  moderation: ReviewModeration,
): string | null {
  if (status === 422 && rule === "invalid_transition") {
    return moderation === "hide" ? ALREADY_HIDDEN_MESSAGE : ALREADY_PUBLISHED_MESSAGE;
  }
  if (status === 404) return UNKNOWN_REVIEW_MESSAGE;
  return null;
}
