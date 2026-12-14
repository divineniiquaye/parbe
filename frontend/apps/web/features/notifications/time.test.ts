import assert from "node:assert/strict";
import { test } from "node:test";

import { absoluteTime, relativeTime } from "./time.ts";

/* Times read on the Ghana clock (GMT all year), the same words on the server and in the browser. */

const NOW = new Date("2026-12-03T12:00:00.000Z");

test("a row created a moment ago reads as just now, not as a future time", () => {
  assert.equal(relativeTime("2026-12-03T11:59:40.000Z", NOW), "Just now");
  assert.equal(relativeTime("2026-12-03T12:05:00.000Z", NOW), "Just now");
});

test("minutes, hours, yesterday and the date are read in that order", () => {
  assert.equal(relativeTime("2026-12-03T11:55:00.000Z", NOW), "5 min ago");
  assert.equal(relativeTime("2026-12-03T09:00:00.000Z", NOW), "3 h ago");
  assert.equal(relativeTime("2026-12-02T10:00:00.000Z", NOW), "Yesterday");
  assert.equal(relativeTime("2026-11-28T08:00:00.000Z", NOW), "28 Nov");
  assert.equal(relativeTime("2025-12-30T08:00:00.000Z", NOW), "30 Dec 2025");
});

test("the absolute time is the day, the month and the Ghana clock", () => {
  assert.equal(absoluteTime("2026-12-02T14:05:00.000Z"), "2 Dec, 14:05");
});
