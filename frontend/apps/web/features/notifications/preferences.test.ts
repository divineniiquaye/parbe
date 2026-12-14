import assert from "node:assert/strict";
import { test } from "node:test";

import { applyChange, cellFor, CHANNEL_ORDER, TOPIC_LABEL } from "./preferences.ts";
import type { Preferences } from "./types.ts";

/*
 * "What we send you" for a guest (api.md §32.1, §32.7). A channel the topic does not list is absent
 * and never switchable; a locked pair stays on whatever a change asks for.
 */

const PREFS: Preferences = {
  audience: "guest",
  topics: [
    {
      topic: "bookings",
      channels: {
        email: { enabled: true, locked: true },
        sms: { enabled: true, locked: false },
        push: { enabled: false, locked: false },
      },
    },
    { topic: "payments", channels: { push: { enabled: true, locked: false } } },
  ],
};

test("a locked pair cannot be switched off and an absent pair has no switch", () => {
  const bookings = PREFS.topics[0];
  assert.ok(bookings);
  assert.deepEqual(cellFor(bookings, "email"), { state: "locked", enabled: true });
  assert.deepEqual(cellFor(bookings, "push"), { state: "off", enabled: false });
  const payments = PREFS.topics[1];
  assert.ok(payments);
  assert.deepEqual(cellFor(payments, "sms"), { state: "absent", enabled: false });
});

test("a change moves only the named pair", () => {
  const next = applyChange(PREFS, { topic: "bookings", channel: "push", enabled: true });
  assert.equal(next.topics[0]?.channels.push?.enabled, true);
  assert.equal(next.topics[0]?.channels.sms?.enabled, true, "other channels keep their state");
  assert.equal(next.topics[1], PREFS.topics[1], "other topics keep their reference");
});

test("a change to a locked or absent pair leaves the preferences as they were", () => {
  assert.deepEqual(
    applyChange(PREFS, { topic: "bookings", channel: "email", enabled: false }),
    PREFS,
  );
  assert.deepEqual(applyChange(PREFS, { topic: "payments", channel: "sms", enabled: true }), PREFS);
});

test("guests get the four guest topics and the three channels, labelled plainly", () => {
  assert.deepEqual(CHANNEL_ORDER, ["email", "sms", "push"]);
  assert.equal(TOPIC_LABEL.bookings, "Bookings");
  assert.equal(TOPIC_LABEL.chat, "Chat");
});
