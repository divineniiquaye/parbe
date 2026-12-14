import assert from "node:assert/strict";
import { test } from "node:test";

import {
  currency,
  email,
  isoDate,
  isRealDate,
  memberRole,
  memberRoleValues,
  timezone,
} from "./common.ts";

test("member roles are owner, admin and member, and nothing else", () => {
  assert.deepEqual([...memberRoleValues], ["owner", "admin", "member"]);
  assert.equal(memberRole.safeParse("member").success, true);
  assert.equal(memberRole.safeParse("superuser").success, false);
  assert.equal(memberRole.safeParse("Member").success, false);
});

test("dates must exist, not only match the shape", () => {
  assert.equal(isRealDate("2028-02-29"), true, "2028 is a leap year");
  assert.equal(isRealDate("2027-02-29"), false);
  assert.equal(isoDate.safeParse("2026-13-01").success, false);
});

test("currency is three upper-case letters and timezone is an IANA name", () => {
  assert.equal(currency.safeParse("USD").success, true);
  assert.equal(currency.safeParse("usd").success, false);
  assert.equal(timezone.safeParse("America/New_York").success, true);
  assert.equal(timezone.safeParse("Not a zone").success, false);
});

test("email is required to be well formed and at most 254 characters", () => {
  assert.equal(email.safeParse("owner@example.com").success, true);
  assert.equal(email.safeParse("owner at example").success, false);
  assert.equal(email.safeParse(`${"a".repeat(250)}@example.com`).success, false);
});
