import assert from "node:assert/strict";
import { test } from "node:test";

import { z } from "zod";

import {
  blobUrl,
  currency,
  httpsUrl,
  isoDate,
  isRealDate,
  memberRole,
  memberRoleValues,
  text,
  timeOfDay,
  timezone,
  uuid,
} from "./common.ts";
import { propertyInput } from "./properties.ts";

test("member roles follow api.md §21.1: owner, admin, manager, support, cleaner, maintenance", () => {
  assert.deepEqual(
    [...memberRoleValues],
    ["owner", "admin", "manager", "support", "cleaner", "maintenance"],
  );
  assert.equal(memberRole.safeParse("support").success, true);
  assert.equal(memberRole.safeParse("superuser").success, false);
  assert.equal(memberRole.safeParse("Support").success, false);
});

test("currency is three upper-case letters", () => {
  assert.equal(currency.safeParse("USD").success, true);
  assert.equal(currency.safeParse("usd").success, false);
  assert.equal(currency.safeParse("US").success, false);
  assert.equal(currency.safeParse("USDX").success, false);
});

test("https-only URLs: other schemes and garbage are rejected", () => {
  assert.equal(httpsUrl.safeParse("https://airbnb.com/rooms/1").success, true);
  assert.equal(httpsUrl.safeParse("http://airbnb.com/rooms/1").success, false);
  assert.equal(httpsUrl.safeParse("javascript:alert(1)").success, false);
  assert.equal(httpsUrl.safeParse("not a url").success, false);
  assert.equal(httpsUrl.safeParse(`https://x.test/${"a".repeat(2050)}`).success, false);
});

test("Blob URLs must sit on the public Vercel Blob host", () => {
  const ok = "https://abc123.public.blob.vercel-storage.com/org/1/property/2/photo-a1b2.jpg";
  assert.equal(blobUrl.safeParse(ok).success, true);
  assert.equal(blobUrl.safeParse("https://evil.example.com/photo.jpg").success, false);
  assert.equal(blobUrl.safeParse("http://abc.public.blob.vercel-storage.com/a.jpg").success, false);
});

test("calendar dates must exist, not just match the pattern", () => {
  assert.equal(isRealDate("2026-02-28"), true);
  assert.equal(isRealDate("2024-02-29"), true);
  assert.equal(isRealDate("2026-02-29"), false);
  assert.equal(isoDate.safeParse("2026-13-01").success, false);
  assert.equal(isoDate.safeParse("2026-1-01").success, false);
});

test("times are HH:MM on a 24-hour clock", () => {
  assert.equal(timeOfDay.safeParse("15:00").success, true);
  assert.equal(timeOfDay.safeParse("24:00").success, false);
  assert.equal(timeOfDay.safeParse("3pm").success, false);
});

test("timezones: UTC or an IANA-shaped name", () => {
  assert.equal(timezone.safeParse("UTC").success, true);
  assert.equal(timezone.safeParse("America/New_York").success, true);
  assert.equal(timezone.safeParse("America/Argentina/Buenos_Aires").success, true);
  assert.equal(timezone.safeParse("new york").success, false);
});

test("request objects are strict: unknown keys are rejected", () => {
  const result = propertyInput.safeParse({ name: "Dune House", rogueField: true });
  assert.equal(result.success, false);
  if (!result.success) {
    assert.ok(result.error.issues.some((issue) => issue.code === "unrecognized_keys"));
  }
});

test("property names are 1..120 characters", () => {
  assert.equal(propertyInput.safeParse({ name: "" }).success, false);
  assert.equal(propertyInput.safeParse({ name: "x".repeat(121) }).success, false);
  assert.equal(propertyInput.safeParse({ name: "x".repeat(120) }).success, true);
});

test("ids must be uuids", () => {
  assert.equal(uuid.safeParse("not-a-uuid").success, false);
  assert.equal(uuid.safeParse("3f2a9c1e-1111-4a2b-8c3d-0123456789ab").success, true);
});

test("text() enforces both bounds", () => {
  const schema = text(2, 4);
  assert.equal(schema.safeParse("a").success, false);
  assert.equal(schema.safeParse("abcd").success, true);
  assert.equal(schema.safeParse("abcde").success, false);
  assert.equal(z.string().safeParse(1).success, false);
});
