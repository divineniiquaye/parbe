import assert from "node:assert/strict";
import { test } from "node:test";

import { absoluteTime, relativeTime } from "./time.ts";

// Ghana keeps GMT all year, so UTC is the local clock in every case below.
const NOW = new Date("2026-12-03T12:00:00Z");

test("recent times read as minutes, then hours, on the same day", () => {
  assert.equal(relativeTime("2026-12-03T11:59:40Z", NOW), "Just now");
  assert.equal(relativeTime("2026-12-03T11:55:00Z", NOW), "5 min ago");
  assert.equal(relativeTime("2026-12-03T09:00:00Z", NOW), "3 h ago");
});

test("the day before reads as yesterday, and older days read as the date", () => {
  assert.equal(relativeTime("2026-12-02T23:30:00Z", NOW), "Yesterday");
  assert.equal(relativeTime("2026-11-28T10:00:00Z", NOW), "28 Nov");
  assert.equal(relativeTime("2025-11-28T10:00:00Z", NOW), "28 Nov 2025");
});

test("a time in the future reads as just now, never as a negative age", () => {
  assert.equal(relativeTime("2026-12-03T12:05:00Z", NOW), "Just now");
});

test("the absolute form is the Ghana clock, the same on the server and in the browser", () => {
  assert.equal(absoluteTime("2026-12-02T14:05:00Z"), "2 Dec, 14:05");
});
