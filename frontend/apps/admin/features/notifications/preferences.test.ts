import assert from "node:assert/strict";
import { test } from "node:test";

import { applyChange, cellFor, CHANNEL_ORDER, TOPIC_LABEL } from "./preferences.ts";
import type { Preferences, PreferenceTopic } from "./types.ts";

const bookings: PreferenceTopic = {
  topic: "bookings",
  channels: {
    email: { enabled: true, locked: true },
    sms: { enabled: false, locked: false },
  },
};

const reviews: PreferenceTopic = {
  topic: "reviews",
  channels: { push: { enabled: true, locked: false } },
};

const staff: Preferences = { audience: "staff", topics: [bookings, reviews] };

test("a pair reads as on, off, locked or absent, and an absent channel is never switchable", () => {
  assert.deepEqual(cellFor(bookings, "email"), { state: "locked", enabled: true });
  assert.deepEqual(cellFor(bookings, "sms"), { state: "off", enabled: false });
  assert.deepEqual(cellFor(reviews, "push"), { state: "on", enabled: true });
  assert.deepEqual(cellFor(bookings, "push"), { state: "absent", enabled: false });
});

test("the columns keep the contract order and every topic has a label", () => {
  assert.deepEqual([...CHANNEL_ORDER], ["email", "sms", "push"]);
  assert.equal(TOPIC_LABEL.bookings, "Bookings");
  assert.equal(TOPIC_LABEL.account, "Account");
});

test("a change moves only its own pair", () => {
  const next = applyChange(staff, { topic: "bookings", channel: "sms", enabled: true });
  const [changed, untouched] = next.topics;
  assert.ok(changed && untouched);
  assert.deepEqual(cellFor(changed, "sms"), { state: "on", enabled: true });
  assert.deepEqual(cellFor(changed, "email"), { state: "locked", enabled: true });
  assert.equal(untouched, reviews, "other topics keep their reference");
});

test("a locked pair never changes, even when a change names it", () => {
  const next = applyChange(staff, { topic: "bookings", channel: "email", enabled: false });
  const [changed] = next.topics;
  assert.ok(changed);
  assert.deepEqual(cellFor(changed, "email"), { state: "locked", enabled: true });
});

test("a change to a channel the topic does not list changes nothing", () => {
  const next = applyChange(staff, { topic: "reviews", channel: "email", enabled: true });
  assert.deepEqual(next, staff);
});
