import assert from "node:assert/strict";
import { test } from "node:test";

import { reservationInput, reservationPatch } from "./reservations.ts";

const LISTING = "3f2a9c1e-1111-4a2b-8c3d-0123456789ab";

const base = {
  listingId: LISTING,
  guestName: "Jordan Lee",
  checkIn: "2026-12-01",
  checkOut: "2026-12-04",
};

test("checkOut must be strictly after checkIn", () => {
  assert.equal(reservationInput.safeParse(base).success, true);
  assert.equal(
    reservationInput.safeParse({ ...base, checkOut: "2026-12-01" }).success,
    false,
    "same day is not a stay",
  );
  const result = reservationInput.safeParse({ ...base, checkOut: "2026-11-30" });
  assert.equal(result.success, false);
  if (!result.success) {
    assert.deepEqual(result.error.issues[0]?.path, ["checkOut"]);
  }
});

test("guest count is 1..50 and guest name is required", () => {
  assert.equal(reservationInput.safeParse({ ...base, guestCount: 0 }).success, false);
  assert.equal(reservationInput.safeParse({ ...base, guestCount: 51 }).success, false);
  assert.equal(reservationInput.safeParse({ ...base, guestCount: 50 }).success, true);
  const { guestName: _omit, ...noName } = base;
  assert.equal(reservationInput.safeParse(noName).success, false);
});

test("POST accepts only tentative or confirmed as an initial status", () => {
  assert.equal(reservationInput.safeParse({ ...base, status: "tentative" }).success, true);
  assert.equal(reservationInput.safeParse({ ...base, status: "checked_in" }).success, false);
  assert.equal(reservationInput.safeParse({ ...base, status: "cancelled" }).success, false);
});

test("PATCH is partial and checks date order only when both dates are sent", () => {
  assert.equal(reservationPatch.safeParse({ notes: "late arrival" }).success, true);
  assert.equal(
    reservationPatch.safeParse({ checkOut: "2026-11-01" }).success,
    true,
    "service checks against stored checkIn",
  );
  assert.equal(
    reservationPatch.safeParse({ checkIn: "2026-12-05", checkOut: "2026-12-04" }).success,
    false,
  );
});

test("PATCH cannot move a reservation to another listing", () => {
  assert.equal(reservationPatch.safeParse({ listingId: LISTING }).success, false);
});

test("guest email must be an email and nullable on PATCH clears it", () => {
  assert.equal(
    reservationInput.safeParse({ ...base, guestEmail: "jordan@example.com" }).success,
    true,
  );
  assert.equal(
    reservationInput.safeParse({ ...base, guestEmail: "jordan at example" }).success,
    false,
  );
  assert.equal(reservationPatch.safeParse({ guestEmail: null }).success, true);
});

test("currency on a reservation must be an ISO code", () => {
  assert.equal(
    reservationInput.safeParse({ ...base, totalMinor: 97500, currency: "USD" }).success,
    true,
  );
  assert.equal(
    reservationInput.safeParse({ ...base, totalMinor: 97500, currency: "usd" }).success,
    false,
  );
  assert.equal(reservationInput.safeParse({ ...base, totalMinor: -1 }).success, false);
});
