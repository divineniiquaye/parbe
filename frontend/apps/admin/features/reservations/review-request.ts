import type { ReservationReview, ReviewChannel } from "@superhost/validation";

/*
 * The review request card's rules, kept apart from the components and the API call so the node
 * tests cover them (api.md §25.1, data-model.md §10.4). No sentence ever shows a machine code.
 */

export const ALREADY_REVIEWED_MESSAGE = "This stay already has a review.";
export const REVIEW_NOT_OPEN_MESSAGE = "Review requests open when the guest checks in.";
export const NO_CONTACT_MESSAGE =
  "This guest has no verified email or Ghana phone number to send the link to.";
export const REQUEST_LIMIT_MESSAGE =
  "This stay has had several review requests today. Try again later.";
export const UNKNOWN_STAY_MESSAGE = "That stay does not exist, or you cannot see it.";

export function requestableChannels(contacts: ReservationReview["contacts"]): ReviewChannel[] {
  const channels: ReviewChannel[] = [];
  if (contacts.email) channels.push("email");
  if (contacts.sms) channels.push("sms");
  return channels;
}

export function reviewRequestBlocker(
  data: Pick<ReservationReview, "review" | "eligible" | "contacts">,
): string | null {
  if (data.review !== null) return ALREADY_REVIEWED_MESSAGE;
  if (!data.eligible) return REVIEW_NOT_OPEN_MESSAGE;
  if (!data.contacts.email && !data.contacts.sms) return NO_CONTACT_MESSAGE;
  return null;
}

export function reviewRequestRefusalMessage(
  status: number,
  rule: string | undefined,
): string | null {
  if (status === 429) return REQUEST_LIMIT_MESSAGE;
  if (status === 404) return UNKNOWN_STAY_MESSAGE;
  if (status !== 422) return null;
  switch (rule) {
    case "review_not_open":
      return REVIEW_NOT_OPEN_MESSAGE;
    case "already_reviewed":
      return ALREADY_REVIEWED_MESSAGE;
    case "no_contact":
      return NO_CONTACT_MESSAGE;
    default:
      return null;
  }
}
