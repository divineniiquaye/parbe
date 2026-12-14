import assert from "node:assert/strict";
import { test } from "node:test";

import { financeMessage, reportMessage } from "./report-message.ts";

/*
 * Negative first: a refused report is always one plain sentence, never a crash or an empty string.
 * A 400 is about the dates, not a stack trace (api.md §28, design-tokens.md §8.8).
 */

test("an API 400 becomes a sentence about the dates, never an error page", () => {
  assert.equal(
    reportMessage(400, "Some fields are invalid."),
    "These dates could not be read. Choose another range.",
  );
  assert.equal(reportMessage(400, ""), "These dates could not be read. Choose another range.");
});

test("a 403 says the role cannot read reports, without internals", () => {
  assert.equal(reportMessage(403, "forbidden"), "Your role cannot read these reports.");
});

test("other failures keep the API's sentence, or a safe fallback", () => {
  assert.equal(
    reportMessage(500, "Something went wrong. Try again."),
    "Something went wrong. Try again.",
  );
  assert.equal(reportMessage(502, "  "), "The report could not be loaded. Try again.");
  assert.equal(reportMessage(500, ""), "The report could not be loaded. Try again.");
});

/*
 * Finance (FN-02, api.md §34, design-tokens.md §8.8): a 400 names the window limit, and a 403 names
 * the roles that may open Finance. Both are sentences in the Finance tab, never an error page.
 */

test("a Finance 400 says the period is too long, as design-tokens §8.8 words it", () => {
  assert.equal(
    financeMessage(400, "Some fields are invalid."),
    "Choose a period of up to 400 days.",
  );
  assert.equal(financeMessage(400, ""), "Choose a period of up to 400 days.");
});

test("a Finance 403 names the roles that may open Finance", () => {
  assert.equal(financeMessage(403, "forbidden"), "Finance is for owners, admins and managers.");
});

test("other Finance failures keep the API's sentence, or a safe fallback", () => {
  assert.equal(
    financeMessage(500, "Something went wrong. Try again."),
    "Something went wrong. Try again.",
  );
  assert.equal(financeMessage(502, "  "), "The report could not be loaded. Try again.");
});
