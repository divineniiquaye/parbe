import assert from "node:assert/strict";
import { test } from "node:test";

import { describeRequestError } from "./request-errors.ts";

test("an expired hold and an answered request read as plain sentences", () => {
  assert.match(
    describeRequestError(422, { rule: "hold_expired" }) ?? "",
    /^The hold on this request/,
  );
  assert.match(
    describeRequestError(422, { rule: "invalid_transition" }) ?? "",
    /^This request was already answered/,
  );
});

test("other failures are left to the shared error mapping", () => {
  assert.equal(describeRequestError(422, { rule: "too_many_guests" }), null);
  assert.equal(describeRequestError(422, undefined), null);
  assert.equal(describeRequestError(403, { rule: "hold_expired" }), null);
  assert.equal(describeRequestError(500, { rule: "invalid_transition" }), null);
});
