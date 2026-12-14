import assert from "node:assert/strict";
import { test } from "node:test";

import { bookingRequestInput, declineBookingInput } from "./bookings.ts";
import { guestProfilePatch } from "./guest.ts";

const KEY = "00000000-0000-4000-8000-000000000000";

function request(overrides: Record<string, unknown> = {}) {
  return {
    propertySlug: "osu-garden-flat",
    checkIn: "2026-12-10",
    checkOut: "2026-12-13",
    guestCount: 2,
    guestName: "Ama Mensah",
    contactPhone: "+233241234567",
    notes: "Arriving late.",
    idempotencyKey: KEY,
    ...overrides,
  };
}

test("a valid request passes, and a same-day space request may use one date", () => {
  assert.equal(bookingRequestInput.safeParse(request()).success, true);
  assert.equal(
    bookingRequestInput.safeParse(
      request({
        checkIn: "2026-12-13",
        checkOut: "2026-12-13",
        startTime: "09:00",
        endTime: "18:00",
      }),
    ).success,
    true,
  );
  const reversed = bookingRequestInput.safeParse(
    request({ checkIn: "2026-12-14", checkOut: "2026-12-13" }),
  );
  assert.equal(reversed.success, false);
  assert.deepEqual(reversed.error?.issues[0]?.path, ["checkOut"]);
});

test("unknown keys, a bad guest count and a non-E.164 phone are refused", () => {
  assert.equal(bookingRequestInput.safeParse(request({ extra: "x" })).success, false);
  assert.equal(bookingRequestInput.safeParse(request({ guestCount: 0 })).success, false);
  assert.equal(bookingRequestInput.safeParse(request({ guestCount: 51 })).success, false);
  assert.equal(bookingRequestInput.safeParse(request({ guestCount: 2.5 })).success, false);
  for (const contactPhone of ["0241234567", "+233 24 123 4567", "+0123456789", "call me"]) {
    assert.equal(
      bookingRequestInput.safeParse(request({ contactPhone })).success,
      false,
      contactPhone,
    );
  }
  assert.equal(
    bookingRequestInput.safeParse(request({ idempotencyKey: "not-a-uuid" })).success,
    false,
  );
});

test("the slug, name and notes keep their limits", () => {
  assert.equal(bookingRequestInput.safeParse(request({ propertySlug: " " })).success, false);
  assert.equal(bookingRequestInput.safeParse(request({ guestName: "" })).success, false);
  assert.equal(
    bookingRequestInput.safeParse(request({ guestName: "x".repeat(121) })).success,
    false,
  );
  assert.equal(bookingRequestInput.safeParse(request({ notes: "x".repeat(1001) })).success, false);
  assert.equal(bookingRequestInput.safeParse(request({ notes: "x".repeat(1000) })).success, true);
});

test("a decline needs a reason of 1 to 500 characters", () => {
  assert.equal(declineBookingInput.safeParse({ reason: "" }).success, false);
  assert.equal(declineBookingInput.safeParse({ reason: "   " }).success, false);
  assert.equal(declineBookingInput.safeParse({ reason: "x".repeat(501) }).success, false);
  assert.equal(declineBookingInput.safeParse({ reason: "No longer available." }).success, true);
  assert.equal(declineBookingInput.safeParse({ reason: "ok", extra: true }).success, false);
});

test("a guest name is 1 to 120 characters and nothing else", () => {
  assert.equal(guestProfilePatch.safeParse({ name: "Ama" }).success, true);
  assert.equal(guestProfilePatch.safeParse({ name: "" }).success, false);
  assert.equal(guestProfilePatch.safeParse({ name: "x".repeat(121) }).success, false);
  assert.equal(guestProfilePatch.safeParse({ name: "Ama", email: "a@b.co" }).success, false);
});
