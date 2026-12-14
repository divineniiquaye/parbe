import assert from "node:assert/strict";
import { test } from "node:test";

import {
  cancelFailureMessage,
  CANNOT_CANCEL_MESSAGE,
  HOLD_EXPIRED_MESSAGE,
  quoteProblemMessage,
  requestFailureMessage,
  type StayRules,
} from "./errors.ts";

const RULES: StayRules = { minNights: 2, maxNights: 30, maxGuests: 4 };
const SPACE_RULES: StayRules = { ...RULES, kind: "space" };

test("a lost race reads as dates taken, not as a machine code", () => {
  const message = requestFailureMessage(
    { status: 409, code: "CALENDAR_CONFLICT", rule: "", retryAfterSeconds: null },
    RULES,
  );
  assert.match(message, /taken/);
  assert.match(message, /different dates/);
});

test("every 422 request rule has its own sentence", () => {
  const rules = [
    "stay_length",
    "date_out_of_range",
    "invalid_time",
    "too_many_guests",
    "contact_unverified",
    "too_many_open_requests",
    "storefront_not_configured",
    "idempotency_key_reused",
    "experience_unavailable",
  ];
  const seen = new Set<string>();
  for (const rule of rules) {
    const message = requestFailureMessage(
      { status: 422, code: "BUSINESS_RULE", rule, retryAfterSeconds: null },
      RULES,
    );
    assert.ok(message.length > 20, rule);
    seen.add(message);
  }
  assert.equal(seen.size, rules.length, "no two rules share a sentence");
  assert.match(
    requestFailureMessage(
      { status: 422, code: "BUSINESS_RULE", rule: "stay_length", retryAfterSeconds: null },
      RULES,
    ),
    /2–30 nights/,
  );
  assert.equal(
    requestFailureMessage(
      {
        status: 422,
        code: "BUSINESS_RULE",
        rule: "experience_unavailable",
        retryAfterSeconds: null,
      },
      RULES,
    ),
    "One of those experiences is not available for these dates.",
    "api.md §31.3: never says which experience, or why",
  );
});

test("429 names the wait in minutes", () => {
  assert.equal(
    requestFailureMessage(
      { status: 429, code: "RATE_LIMITED", rule: "", retryAfterSeconds: 30 },
      RULES,
    ),
    "Too many requests just now. Try again in a minute.",
  );
  assert.equal(
    requestFailureMessage(
      { status: 429, code: "RATE_LIMITED", rule: "", retryAfterSeconds: 150 },
      RULES,
    ),
    "Too many requests just now. Try again in 3 minutes.",
  );
});

test("cancel maps hold_expired and invalid_transition to the card's sentences", () => {
  assert.equal(
    cancelFailureMessage({
      status: 422,
      code: "BUSINESS_RULE",
      rule: "hold_expired",
      retryAfterSeconds: null,
    }),
    HOLD_EXPIRED_MESSAGE,
  );
  for (const rule of ["invalid_transition", "contact_us_to_cancel"]) {
    assert.equal(
      cancelFailureMessage({
        status: 422,
        code: "BUSINESS_RULE",
        rule,
        retryAfterSeconds: null,
      }),
      CANNOT_CANCEL_MESSAGE,
    );
  }
  assert.equal(HOLD_EXPIRED_MESSAGE, "This request has already expired.");
  assert.equal(CANNOT_CANCEL_MESSAGE, "This request can no longer be cancelled.");
});

test("quote problems name the rule in guest words", () => {
  assert.match(quoteProblemMessage("stay_length", RULES), /2–30 nights/);
  assert.match(quoteProblemMessage("too_many_guests", RULES), /up to 4 guests/);
  assert.match(quoteProblemMessage("date_out_of_range", RULES), /today/);
  assert.match(quoteProblemMessage("unavailable", RULES), /not free/);
});

test("a space speaks in days and is called a space, not an apartment", () => {
  assert.match(
    requestFailureMessage(
      { status: 422, code: "BUSINESS_RULE", rule: "stay_length", retryAfterSeconds: null },
      SPACE_RULES,
    ),
    /space takes bookings of 2–30 days/,
  );
  assert.match(quoteProblemMessage("too_many_guests", SPACE_RULES), /space holds up to 4 guests/);
  assert.match(
    requestFailureMessage(
      { status: 404, code: "NOT_FOUND", rule: "", retryAfterSeconds: null },
      SPACE_RULES,
    ),
    /space is not taking requests/,
  );
});
