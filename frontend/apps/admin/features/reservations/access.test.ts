import assert from "node:assert/strict";
import { test } from "node:test";

import { canSeePayments, PAYMENTS_FORBIDDEN_MESSAGE } from "./access.ts";

/*
 * api.md §29: the payments route takes O, A, M and S; cleaners and maintenance are refused. The
 * matrix is checked here so the page never fetches a card the API would hide.
 */

test("cleaners and maintenance never see the payments card", () => {
  assert.equal(canSeePayments("cleaner"), false);
  assert.equal(canSeePayments("maintenance"), false);
});

test("owners, admins, managers and support see the payments card", () => {
  for (const role of ["owner", "admin", "manager", "support"]) {
    assert.equal(canSeePayments(role), true, role);
  }
});

test("an unknown or missing role is refused, and the refusal is a sentence", () => {
  assert.equal(canSeePayments("guest"), false);
  assert.equal(canSeePayments(""), false);
  assert.match(PAYMENTS_FORBIDDEN_MESSAGE, /^Only owners, admins, managers and support/);
  assert.doesNotMatch(PAYMENTS_FORBIDDEN_MESSAGE, /403|FORBIDDEN|error/i);
});
