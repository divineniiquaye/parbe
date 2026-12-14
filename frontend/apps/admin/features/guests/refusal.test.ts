import assert from "node:assert/strict";
import { test } from "node:test";

import {
  ACTIVE_RESTRICTION_MESSAGE,
  ALREADY_LIFTED_MESSAGE,
  guestRefusalMessage,
  STAFF_MEMBER_MESSAGE,
  UNKNOWN_GUEST_MESSAGE,
} from "./refusal.ts";

/*
 * Negative first: the refusals the API sends for a second restriction, a staff member, a lifted
 * restriction and an unknown guest each read as a plain sentence, never as a code. Anything else
 * keeps the shared mapping.
 */

test("a second active restriction reads as an instruction", () => {
  assert.equal(guestRefusalMessage(409, "CONFLICT"), ACTIVE_RESTRICTION_MESSAGE);
  assert.equal(
    guestRefusalMessage(409, undefined),
    "This guest already has an active restriction. Lift it first.",
  );
});

test("a staff member is refused in a plain sentence", () => {
  assert.equal(guestRefusalMessage(422, "staff_member"), STAFF_MEMBER_MESSAGE);
  assert.equal(
    guestRefusalMessage(422, "staff_member"),
    "This person is a member of the team and cannot be restricted.",
  );
});

test("a lifted restriction says it is already lifted", () => {
  assert.equal(guestRefusalMessage(422, "invalid_transition"), ALREADY_LIFTED_MESSAGE);
});

test("an unknown or foreign guest is not found", () => {
  assert.equal(guestRefusalMessage(404, "NOT_FOUND"), UNKNOWN_GUEST_MESSAGE);
});

test("other errors keep the shared mapping", () => {
  assert.equal(guestRefusalMessage(403, "FORBIDDEN"), null);
  assert.equal(guestRefusalMessage(422, "some_other_rule"), null);
  assert.equal(guestRefusalMessage(500, "INTERNAL_ERROR"), null);
});
