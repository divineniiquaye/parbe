import type { QuoteProblem } from "@superhost/validation";

/*
 * The API's codes and rule names become the plain sentences the website shows (api.md §16). Nothing
 * here invents a state the API did not report: an unknown rule falls back to a general sentence.
 * Pure functions, so `node --test` covers them without a server.
 */

export interface StayRules {
  minNights: number;
  maxNights: number;
  maxGuests: number;
  kind?: "apartment" | "space";
}

export interface BookingFailure {
  status: number;
  code: string;
  rule: string;
  retryAfterSeconds: number | null;
}

export const HOLD_EXPIRED_MESSAGE = "This request has already expired.";
export const CANNOT_CANCEL_MESSAGE = "This request can no longer be cancelled.";

function stayLength(rules: StayRules): string {
  const noun = rules.kind === "space" ? "space" : "apartment";
  const unit = rules.kind === "space" ? "days" : "nights";
  return `This ${noun} takes bookings of ${rules.minNights}–${rules.maxNights} ${unit}.`;
}

function retryMessage(seconds: number | null): string {
  if (seconds === null || seconds <= 0) return "Too many requests just now. Try again shortly.";
  const wait = Math.ceil(seconds / 60);
  return wait <= 1
    ? "Too many requests just now. Try again in a minute."
    : `Too many requests just now. Try again in ${wait} minutes.`;
}

export function requestFailureMessage(failure: BookingFailure, rules: StayRules): string {
  if (failure.status === 404) {
    const noun = rules.kind === "space" ? "space" : "apartment";
    return `That ${noun} is not taking requests right now. Choose another ${noun}.`;
  }
  if (failure.status === 429 || failure.code === "RATE_LIMITED") {
    return retryMessage(failure.retryAfterSeconds);
  }
  if (failure.code === "CALENDAR_CONFLICT") {
    return "Those dates were taken while you were booking. Choose different dates.";
  }
  if (failure.status === 422 || failure.code === "BUSINESS_RULE") {
    switch (failure.rule) {
      case "stay_length":
        return stayLength(rules);
      case "date_out_of_range":
        return "Choose dates from today onward.";
      case "invalid_time":
        return "Choose times inside the property's access hours. For a one-day space, the end time must be after the start.";
      case "too_many_guests":
        return rules.kind === "space"
          ? `This space holds up to ${rules.maxGuests} guests.`
          : `This apartment sleeps up to ${rules.maxGuests} guests.`;
      case "contact_unverified":
        return "Verify your email or phone first, then send the request again. Open your account to check your contacts.";
      case "too_many_open_requests":
        return "You already have open requests. Wait for us to answer them, or cancel one in My bookings.";
      case "storefront_not_configured":
        return "Requests are not open yet. Contact us and we will help you book.";
      case "idempotency_key_reused":
        return "This request was already sent with different details. Start a new request.";
      case "experience_unavailable":
        // api.md §31.3: never says which experience, or why.
        return "One of those experiences is not available for these dates.";
      default:
        return "We could not take this request. Check the details and try again.";
    }
  }
  if (failure.status === 400) {
    return "Some details were not accepted. Check the form and try again.";
  }
  if (failure.status === 401) {
    return "Your session has ended. Sign in again to send the request.";
  }
  return "Something went wrong. Your request was not sent. Try again.";
}

export function cancelFailureMessage(failure: BookingFailure): string {
  if (failure.status === 404) return "That request does not exist.";
  if (failure.status === 422 || failure.code === "BUSINESS_RULE") {
    if (failure.rule === "hold_expired") return HOLD_EXPIRED_MESSAGE;
    if (failure.rule === "invalid_transition" || failure.rule === "contact_us_to_cancel") {
      return CANNOT_CANCEL_MESSAGE;
    }
  }
  return "We could not cancel this request. Try again, or contact us.";
}

export function quoteProblemMessage(problem: QuoteProblem, rules: StayRules): string {
  switch (problem) {
    case "stay_length":
      return stayLength(rules);
    case "too_many_guests":
      return rules.kind === "space"
        ? `This space holds up to ${rules.maxGuests} guests.`
        : `This apartment sleeps up to ${rules.maxGuests} guests.`;
    case "date_out_of_range":
      return "Choose dates from today onward.";
    case "unavailable":
      return "Those dates are not free. Choose another range.";
  }
}

export function firstQuoteProblem(
  problems: readonly QuoteProblem[],
  rules: StayRules,
): string | null {
  const [problem] = problems;
  return problem ? quoteProblemMessage(problem, rules) : null;
}
