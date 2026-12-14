import assert from "node:assert/strict";
import { test } from "node:test";

import type { StaffRole } from "../../lib/roles.ts";
import {
  BILLS_FORBIDDEN_MESSAGE,
  canDeleteExpense,
  canSeeBills,
  canWriteExpenses,
} from "./access.ts";

/*
 * Negative first (data-model.md §13.3, design-tokens.md §10.1): support, cleaners and maintenance
 * never see Bills & repairs, and managers never see Delete. The API refuses the same calls with 403.
 */

const ALL: readonly StaffRole[] = [
  "owner",
  "admin",
  "manager",
  "support",
  "cleaner",
  "maintenance",
];

test("support, cleaners and maintenance get the forbidden state, not the tab", () => {
  for (const role of ["support", "cleaner", "maintenance"] as const) {
    assert.equal(canSeeBills(role), false, `${role} must not see bills`);
    assert.equal(canWriteExpenses(role), false, `${role} must not write expenses`);
    assert.equal(canDeleteExpense(role), false, `${role} must not delete expenses`);
  }
  assert.equal(BILLS_FORBIDDEN_MESSAGE, "Bills and repairs are for owners, admins and managers.");
});

test("owners, admins and managers see and write bills", () => {
  for (const role of ["owner", "admin", "manager"] as const) {
    assert.equal(canSeeBills(role), true);
    assert.equal(canWriteExpenses(role), true);
  }
});

test("only owners and admins delete; a manager does not", () => {
  assert.equal(canDeleteExpense("owner"), true);
  assert.equal(canDeleteExpense("admin"), true);
  assert.equal(canDeleteExpense("manager"), false);
});

test("every role is covered by the matrix", () => {
  for (const role of ALL) {
    assert.ok(typeof canSeeBills(role) === "boolean", role);
  }
});
