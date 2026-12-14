import assert from "node:assert/strict";
import { test } from "node:test";

import {
  ALREADY_HIDDEN_MESSAGE,
  ALREADY_PUBLISHED_MESSAGE,
  reviewRefusalMessage,
  UNKNOWN_REVIEW_MESSAGE,
} from "./refusal.ts";

/*
 * Negative first: hiding a hidden review or unhiding a published one reads as a sentence, never as
 * a code (api.md §25.1, 422 invalid_transition), and an unknown review says so.
 */

test("hiding a hidden review says it is already hidden", () => {
  assert.equal(
    reviewRefusalMessage(422, "invalid_transition", "hide"),
    "This review is already hidden.",
  );
  assert.equal(ALREADY_HIDDEN_MESSAGE, reviewRefusalMessage(422, "invalid_transition", "hide"));
});

test("unhiding a published review says it is already published", () => {
  assert.equal(
    reviewRefusalMessage(422, "invalid_transition", "unhide"),
    "This review is already published.",
  );
  assert.equal(
    ALREADY_PUBLISHED_MESSAGE,
    reviewRefusalMessage(422, "invalid_transition", "unhide"),
  );
});

test("an unknown or foreign review is not found", () => {
  assert.equal(reviewRefusalMessage(404, "NOT_FOUND", "hide"), UNKNOWN_REVIEW_MESSAGE);
  assert.equal(
    reviewRefusalMessage(404, "NOT_FOUND", "unhide"),
    "That review no longer exists, or you cannot see it.",
  );
});

test("other errors keep the shared mapping", () => {
  assert.equal(reviewRefusalMessage(403, "FORBIDDEN", "hide"), null);
  assert.equal(reviewRefusalMessage(422, "some_other_rule", "hide"), null);
  assert.equal(reviewRefusalMessage(400, "BAD_REQUEST", "unhide"), null);
  assert.equal(reviewRefusalMessage(500, "INTERNAL_ERROR", "hide"), null);
});
