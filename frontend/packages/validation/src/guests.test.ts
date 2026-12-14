import assert from "node:assert/strict";
import { test } from "node:test";

import {
  guestKey,
  guestLiftInput,
  guestRestrictionInput,
  guestRestrictionInputFor,
  MAX_SUSPENSION_DAYS,
  suspensionEndProblem,
} from "./guests.ts";

/*
 * Negative first: the restriction body rejects what api.md §22.2 and data-model.md §10.3 refuse —
 * a suspension without an end, a ban with one, a short or long reason and an end date outside the
 * window. The API checks every rule again.
 */

const TODAY = "2026-12-02";
const SUSPENSION = { kind: "suspended", untilOn: "2027-01-15", reason: "Unpaid balance." };
const BAN = { kind: "banned", reason: "Repeated damage to the apartment." };

test("a suspension must carry its end date, and a ban must not", () => {
  assert.equal(guestRestrictionInput.safeParse(SUSPENSION).success, true);

  const noEnd = guestRestrictionInput.safeParse({ kind: "suspended", reason: "Unpaid balance." });
  assert.equal(noEnd.success, false);
  if (!noEnd.success) assert.deepEqual(noEnd.error.issues[0]?.path, ["untilOn"]);

  const banWithEnd = guestRestrictionInput.safeParse({ ...BAN, untilOn: "2027-01-15" });
  assert.equal(banWithEnd.success, false);
  if (!banWithEnd.success) {
    assert.deepEqual(banWithEnd.error.issues[0]?.path, ["untilOn"]);
    assert.equal(banWithEnd.error.issues[0]?.message, "A ban has no end date.");
  }

  assert.equal(guestRestrictionInput.safeParse(BAN).success, true);
});

test("a reason is trimmed and held to 3..500 characters", () => {
  for (const reason of ["", "ab", "   ab   "]) {
    assert.equal(
      guestRestrictionInput.safeParse({ ...BAN, reason }).success,
      false,
      JSON.stringify(reason),
    );
  }
  assert.equal(guestRestrictionInput.safeParse({ ...BAN, reason: "x".repeat(500) }).success, true);
  assert.equal(guestRestrictionInput.safeParse({ ...BAN, reason: "x".repeat(501) }).success, false);

  const parsed = guestRestrictionInput.parse({ ...BAN, reason: "  repeated damage  " });
  assert.equal(parsed.reason, "repeated damage");
});

test("a suspension ends after today and at most 730 days ahead", () => {
  assert.equal(
    guestRestrictionInputFor(TODAY).safeParse({ ...SUSPENSION, untilOn: TODAY }).success,
    false,
    "today is not after today",
  );
  assert.equal(
    guestRestrictionInputFor(TODAY).safeParse({ ...SUSPENSION, untilOn: "2026-11-30" }).success,
    false,
  );
  assert.equal(
    guestRestrictionInputFor(TODAY).safeParse({ ...SUSPENSION, untilOn: "2026-12-03" }).success,
    true,
  );
  assert.equal(
    guestRestrictionInputFor(TODAY).safeParse({ ...SUSPENSION, untilOn: "2028-12-01" }).success,
    true,
    "the 730th day is allowed",
  );
  assert.equal(
    guestRestrictionInputFor(TODAY).safeParse({ ...SUSPENSION, untilOn: "2028-12-02" }).success,
    false,
    "the 731st day is refused",
  );
  assert.equal(MAX_SUSPENSION_DAYS, 730);
  assert.equal(suspensionEndProblem("2028-12-01", TODAY), undefined);
  assert.equal(suspensionEndProblem("2028-12-02", TODAY), "Choose a date within 730 days.");
});

test("a restriction body rejects unknown keys and a missing kind", () => {
  assert.equal(guestRestrictionInput.safeParse({ ...BAN, guestKey: "u_x" }).success, false);
  assert.equal(guestRestrictionInput.safeParse({ reason: "Repeated damage." }).success, false);
  assert.equal(guestRestrictionInput.safeParse({ ...BAN, kind: "blocked" }).success, false);
  assert.equal(
    guestRestrictionInput.safeParse({ ...BAN, untilOn: "15 January 2027" }).success,
    false,
  );
});

test("a lift reason uses the same 3..500 bounds", () => {
  assert.equal(guestLiftInput.safeParse({ reason: "ok" }).success, false);
  assert.equal(guestLiftInput.safeParse({ reason: "   sorted   " }).success, true);
  assert.equal(guestLiftInput.safeParse({ reason: "x".repeat(501) }).success, false);
  assert.equal(guestLiftInput.safeParse({ reason: "Sorted out.", other: true }).success, false);
  assert.equal(guestLiftInput.parse({ reason: "  sorted  " }).reason, "sorted");
});

test("guest keys are u_<uuid>, e_<32 hex> or p_<32 hex>", () => {
  assert.equal(guestKey.safeParse("u_6f1c7e2a-3b4d-4c5e-8f90-123456789abc").success, true);
  assert.equal(guestKey.safeParse(`e_${"a".repeat(32)}`).success, true);
  assert.equal(guestKey.safeParse(`p_${"0".repeat(32)}`).success, true);
  assert.equal(guestKey.safeParse("u_6f1c7e2a").success, false);
  assert.equal(guestKey.safeParse(`e_${"g".repeat(32)}`).success, false);
  assert.equal(guestKey.safeParse("ama@example.com").success, false);
  assert.equal(guestKey.safeParse("").success, false);
});
