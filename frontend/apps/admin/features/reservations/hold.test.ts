import assert from "node:assert/strict";
import { test } from "node:test";

import { holdCountdown } from "./hold.ts";

const NOW = Date.parse("2026-11-27T09:00:00Z");
const inHours = (hours: number) => new Date(NOW + hours * 60 * 60 * 1000).toISOString();

test("a live hold reads as hours left, rounded up", () => {
  assert.equal(holdCountdown(inHours(11.5), NOW), "12h left");
  assert.equal(holdCountdown(inHours(24), NOW), "24h left");
});

test("the last hour counts in minutes, never as zero", () => {
  assert.equal(holdCountdown(new Date(NOW + 45 * 60 * 1000).toISOString(), NOW), "45m left");
  assert.equal(holdCountdown(new Date(NOW + 30 * 1000).toISOString(), NOW), "1m left");
});

test("a passed hold says so, and a stay without a hold says nothing", () => {
  assert.equal(holdCountdown(inHours(-1), NOW), "Hold expired");
  assert.equal(holdCountdown(inHours(0), NOW), "Hold expired");
  assert.equal(holdCountdown(null, NOW), null);
  assert.equal(holdCountdown("not an instant", NOW), null);
});
