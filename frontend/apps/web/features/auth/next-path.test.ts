import assert from "node:assert/strict";
import { test } from "node:test";

import {
  AFTER_SIGN_IN,
  GUEST_HOME,
  homeFor,
  requestedPath,
  safeNextPath,
  SIGN_IN_ROUTE,
  signedInPath,
} from "./next-path.ts";

const UNSAFE = [
  undefined,
  null,
  "",
  "   ",
  "https://evil.example/account",
  "//evil.example/account",
  "/\\evil.example",
  "javascript:alert(1)",
  "/account\\..\\admin",
  "/account\nSet-Cookie: x=1",
  `/${"a".repeat(600)}`,
];

test("a same-origin path is kept", () => {
  assert.equal(safeNextPath("/bookings/EB-7K3Q9P"), "/bookings/EB-7K3Q9P");
  assert.equal(
    safeNextPath("/homes/osu-garden-flat/book?checkIn=2026-12-10"),
    "/homes/osu-garden-flat/book?checkIn=2026-12-10",
  );
  assert.equal(safeNextPath(["/account"]), "/account");
});

test("anything that leaves this origin falls back to the account page", () => {
  for (const attempt of UNSAFE) {
    assert.equal(safeNextPath(attempt), AFTER_SIGN_IN, `accepted ${String(attempt)}`);
  }
});

test("a sign-in with no next goes to bookings for a guest and to the account page for staff", () => {
  assert.equal(signedInPath(undefined, false), "/bookings");
  assert.equal(signedInPath(undefined, true), "/account");
  assert.equal(signedInPath([], false), GUEST_HOME);
  assert.equal(homeFor(false), "/bookings");
  assert.equal(homeFor(true), "/account");
});

test("an explicit safe next still wins, for a guest and for staff", () => {
  const book = "/homes/osu-garden-flat/book?checkIn=2026-12-10";
  assert.equal(signedInPath(book, false), book);
  assert.equal(signedInPath(book, true), book);
  assert.equal(signedInPath("/bookings/EB-7K3Q9P", true), "/bookings/EB-7K3Q9P");
  assert.equal(signedInPath("/account", false), "/account");
});

test("an external or malformed next falls back to the home of the person who signed in", () => {
  for (const attempt of UNSAFE) {
    assert.equal(signedInPath(attempt, false), GUEST_HOME, `guest accepted ${String(attempt)}`);
    assert.equal(signedInPath(attempt, true), AFTER_SIGN_IN, `staff accepted ${String(attempt)}`);
  }
});

test("the sign-in page is never a destination, so a sign-in cannot loop back to itself", () => {
  assert.equal(requestedPath(SIGN_IN_ROUTE), null);
  assert.equal(requestedPath("/sign-in?next=%2Faccount"), null);
  assert.equal(requestedPath("/sign-in/"), null);
  assert.equal(signedInPath(SIGN_IN_ROUTE, false), GUEST_HOME);
  assert.equal(safeNextPath(SIGN_IN_ROUTE), AFTER_SIGN_IN);
});

test("a path that is not a destination is reported as null, so the caller can decide by role", () => {
  for (const attempt of UNSAFE) {
    assert.equal(requestedPath(attempt), null, `accepted ${String(attempt)}`);
  }
});
