/*
 * The refusals particular to the integrations routes (api.md §18), as sentences. Anything not
 * listed here is described by lib/api-errors. Every sentence is fixed text, so none can repeat
 * a value the owner typed.
 */

const RULE_MESSAGE: Record<string, string> = {
  secret_required: "Enter the API key before enabling or testing this provider.",
  config_required: "Save the sender details before sending a test.",
  secret_unreadable: "The stored API key cannot be read. Replace it and save again.",
  no_push_subscription:
    "Turn on push in the admin app on this device first, then send the test again.",
};

export interface ApiFailure {
  status: number;
  details?: Record<string, unknown>;
}

export function describeProviderError({ status, details }: ApiFailure): string | null {
  if (status === 422 && typeof details?.rule === "string") {
    return RULE_MESSAGE[details.rule] ?? null;
  }
  if (status === 429) {
    const seconds = details?.retryAfterSeconds;
    const wait = typeof seconds === "number" && seconds > 0 ? `in ${minutes(seconds)}` : "later";
    return `Five tests were sent in the last hour. Try again ${wait}.`;
  }
  if (status === 500) {
    return "The API could not do that. Check that its encryption key is configured, then try again.";
  }
  return null;
}

const ROUTING_RULE_MESSAGE: Record<string, string> = {
  international_otp_requires_switches:
    "Turn on Text messages to other countries and Send sign-in codes through OneSignal first.",
};

export function describeRoutingError({ status, details }: ApiFailure): string | null {
  if (status === 422 && typeof details?.rule === "string") {
    return ROUTING_RULE_MESSAGE[details.rule] ?? null;
  }
  return null;
}

function minutes(seconds: number): string {
  const count = Math.max(1, Math.ceil(seconds / 60));
  return count === 1 ? "1 minute" : `${count} minutes`;
}
