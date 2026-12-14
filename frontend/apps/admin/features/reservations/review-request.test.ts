import assert from "node:assert/strict";
import { test } from "node:test";

import type { ReservationReview } from "@superhost/validation";

import {
  ALREADY_REVIEWED_MESSAGE,
  NO_CONTACT_MESSAGE,
  REQUEST_LIMIT_MESSAGE,
  requestableChannels,
  REVIEW_NOT_OPEN_MESSAGE,
  reviewRequestBlocker,
  reviewRequestRefusalMessage,
  UNKNOWN_STAY_MESSAGE,
} from "./review-request.ts";

/*
 * design-tokens.md §8.8, api.md §25.1: negative cases first. A stay that cannot be reviewed, or a
 * guest with no contact, disables the button with a sentence; each refusal keeps its own sentence.
 */

function state(overrides: Partial<ReservationReview> = {}): ReservationReview {
  return {
    review: null,
    requests: [],
    eligible: true,
    contacts: { email: true, sms: true },
    ...overrides,
  };
}

const SOME_REVIEW = { id: "6f1c7e2a-3b4d-4c5e-8f90-123456789abc" } as ReservationReview["review"];

test("a stay that is not checked in yet cannot be asked for a review", () => {
  assert.equal(reviewRequestBlocker(state({ eligible: false })), REVIEW_NOT_OPEN_MESSAGE);
});

test("a guest with no email and no text number cannot be asked for a review", () => {
  const blocker = reviewRequestBlocker(state({ contacts: { email: false, sms: false } }));
  assert.equal(blocker, NO_CONTACT_MESSAGE);
});

test("a stay that already has a review reports that before anything else", () => {
  const blocker = reviewRequestBlocker(
    state({ review: SOME_REVIEW, eligible: false, contacts: { email: false, sms: false } }),
  );
  assert.equal(blocker, ALREADY_REVIEWED_MESSAGE);
});

test("an eligible stay with one contact is allowed and offers only that channel", () => {
  const emailOnly = state({ contacts: { email: true, sms: false } });
  assert.equal(reviewRequestBlocker(emailOnly), null);
  assert.deepEqual(requestableChannels(emailOnly.contacts), ["email"]);

  const smsOnly = state({ contacts: { email: false, sms: true } });
  assert.equal(reviewRequestBlocker(smsOnly), null);
  assert.deepEqual(requestableChannels(smsOnly.contacts), ["sms"]);

  assert.deepEqual(requestableChannels({ email: true, sms: true }), ["email", "sms"]);
  assert.deepEqual(requestableChannels({ email: false, sms: false }), []);
});

test("the three business rules, the daily limit and an unknown stay each have a sentence", () => {
  assert.equal(reviewRequestRefusalMessage(422, "review_not_open"), REVIEW_NOT_OPEN_MESSAGE);
  assert.equal(reviewRequestRefusalMessage(422, "already_reviewed"), ALREADY_REVIEWED_MESSAGE);
  assert.equal(reviewRequestRefusalMessage(422, "no_contact"), NO_CONTACT_MESSAGE);
  assert.equal(reviewRequestRefusalMessage(429, undefined), REQUEST_LIMIT_MESSAGE);
  assert.equal(reviewRequestRefusalMessage(404, undefined), UNKNOWN_STAY_MESSAGE);
});

test("an error the mapping does not know stays for the shared handler", () => {
  assert.equal(reviewRequestRefusalMessage(422, "something_else"), null);
  assert.equal(reviewRequestRefusalMessage(422, undefined), null);
  assert.equal(reviewRequestRefusalMessage(403, undefined), null);
  assert.equal(reviewRequestRefusalMessage(500, "review_not_open"), null);
});
