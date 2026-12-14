import assert from "node:assert/strict";
import { test } from "node:test";

import { CONVERSATION_CLOSED, describeChatError } from "./errors.ts";

/*
 * api.md §23.3 refusals. Negative first: a reply on a closed conversation must show the API's exact
 * sentence, and a refusal never leaks an internal message.
 */

test("a reply on a closed conversation shows the exact 422 sentence", () => {
  assert.equal(
    describeChatError({ status: 422, code: "BUSINESS_RULE", rule: "conversation_closed" }),
    "This conversation is closed. Reopen it to reply.",
  );
  assert.equal(CONVERSATION_CLOSED, "This conversation is closed. Reopen it to reply.");
});

test("the catalogue limits and an invalid transition keep their own sentences", () => {
  assert.equal(
    describeChatError({ status: 422, code: "BUSINESS_RULE", rule: "too_many_answers" }),
    "Only 20 quick questions can be active at once.",
  );
  assert.equal(
    describeChatError({ status: 422, code: "BUSINESS_RULE", rule: "too_many_replies" }),
    "There is a limit of 50 canned replies.",
  );
  assert.equal(
    describeChatError({ status: 422, code: "BUSINESS_RULE", rule: "invalid_transition" }),
    "That change does not apply to this conversation.",
  );
});

test("reopen conflict, roles and missing rows read as one sentence each", () => {
  assert.equal(
    describeChatError({ status: 409, code: "CONFLICT" }),
    "The visitor already has an open conversation.",
  );
  assert.equal(describeChatError({ status: 403, code: "FORBIDDEN" }), "Your role cannot do that.");
  assert.equal(
    describeChatError({ status: 404, code: "NOT_FOUND" }),
    "That conversation no longer exists or is not visible to you.",
  );
  assert.equal(
    describeChatError({ status: 400, code: "VALIDATION_ERROR" }),
    "Check the highlighted fields.",
  );
});

test("a rate limit uses the API's safe sentence, never an internal", () => {
  assert.equal(
    describeChatError({
      status: 429,
      code: "RATE_LIMITED",
      message: "You are replying quickly. Wait a moment and try again.",
    }),
    "You are replying quickly. Wait a moment and try again.",
  );
  assert.equal(
    describeChatError({ status: 429, code: "RATE_LIMITED", message: "" }),
    "Too many requests. Try again shortly.",
  );
});

test("an unknown failure is a plain sentence with no API detail", () => {
  assert.equal(
    describeChatError({ status: 500, code: "INTERNAL_ERROR", message: "database exploded" }),
    "Something went wrong. Try again.",
  );
});
