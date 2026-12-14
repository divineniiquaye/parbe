import assert from "node:assert/strict";
import { test } from "node:test";

import {
  notificationFeedQueryInput,
  notificationReadInput,
  preferenceChangeInput,
  preferencesUpdateInput,
  pushSubscriptionInput,
} from "./notifications.ts";

/*
 * api.md §32.6 to §32.8 body shapes. The negative cases come first: unknown keys, a read that names both or neither
 * target, an empty or oversized list, a topic or channel outside the contract, and a malformed subscription id are
 * all refused before a server action calls the API.
 */

const ID = "00000000-0000-4000-8000-000000000000";
const OTHER = "11111111-1111-4111-8111-111111111111";

test("unknown keys are rejected by every body and query", () => {
  assert.equal(notificationReadInput.safeParse({ all: true, extra: 1 }).success, false);
  assert.equal(notificationReadInput.safeParse({ ids: [ID], extra: 1 }).success, false);
  assert.equal(
    preferenceChangeInput.safeParse({ topic: "chat", channel: "push", enabled: true, extra: 1 })
      .success,
    false,
  );
  assert.equal(preferencesUpdateInput.safeParse({ changes: [], extra: 1 }).success, false);
  assert.equal(pushSubscriptionInput.safeParse({ subscriptionId: ID, extra: 1 }).success, false);
  assert.equal(notificationFeedQueryInput.safeParse({ unread: true, extra: 1 }).success, false);
});

test("a read names exactly one target", () => {
  assert.equal(notificationReadInput.safeParse({}).success, false, "neither");
  assert.equal(notificationReadInput.safeParse({ ids: [ID], all: true }).success, false, "both");
  assert.equal(notificationReadInput.safeParse({ all: false }).success, false, "all must be true");
  assert.equal(notificationReadInput.safeParse({ ids: [] }).success, false, "at least one id");
  assert.equal(notificationReadInput.safeParse({ ids: ["not-a-uuid"] }).success, false);
  const many = Array.from({ length: 101 }, () => ID);
  assert.equal(notificationReadInput.safeParse({ ids: many }).success, false, "at most 100 ids");
  assert.equal(notificationReadInput.safeParse({ ids: many.slice(0, 100) }).success, true);
  assert.equal(notificationReadInput.safeParse({ ids: [ID, OTHER] }).success, true);
  assert.equal(notificationReadInput.safeParse({ all: true }).success, true);
});

test("a preference change names a listed topic, channel and a boolean", () => {
  assert.equal(
    preferenceChangeInput.safeParse({ topic: "marketing", channel: "push", enabled: true }).success,
    false,
  );
  assert.equal(
    preferenceChangeInput.safeParse({ topic: "chat", channel: "fax", enabled: true }).success,
    false,
  );
  assert.equal(
    preferenceChangeInput.safeParse({ topic: "chat", channel: "push", enabled: "yes" }).success,
    false,
  );
  assert.equal(preferenceChangeInput.safeParse({ topic: "chat", channel: "push" }).success, false);
  assert.equal(
    preferenceChangeInput.safeParse({ topic: "account", channel: "push", enabled: false }).success,
    true,
  );
  assert.equal(
    preferenceChangeInput.safeParse({ topic: "bookings", channel: "sms", enabled: true }).success,
    true,
  );
});

test("a preferences update holds one to thirty changes", () => {
  const change = { topic: "chat", channel: "push", enabled: true } as const;
  assert.equal(preferencesUpdateInput.safeParse({ changes: [] }).success, false);
  assert.equal(
    preferencesUpdateInput.safeParse({ changes: Array.from({ length: 31 }, () => change) }).success,
    false,
  );
  assert.equal(
    preferencesUpdateInput.safeParse({ changes: Array.from({ length: 30 }, () => change) }).success,
    true,
  );
  assert.equal(
    preferencesUpdateInput.safeParse({ changes: [change, { ...change, topic: "x" }] }).success,
    false,
  );
});

test("a push subscription is a uuid and nothing else", () => {
  assert.equal(pushSubscriptionInput.safeParse({ subscriptionId: "abc" }).success, false);
  assert.equal(pushSubscriptionInput.safeParse({ subscriptionId: 7 }).success, false);
  assert.equal(pushSubscriptionInput.safeParse({}).success, false);
  assert.equal(pushSubscriptionInput.safeParse({ subscriptionId: ID }).success, true);
});

test("the feed query takes an unread flag, a limit and a cursor", () => {
  assert.equal(
    notificationFeedQueryInput.safeParse({ unread: "true" }).success,
    false,
    "a real boolean",
  );
  assert.equal(notificationFeedQueryInput.safeParse({ limit: 0 }).success, false);
  assert.equal(notificationFeedQueryInput.safeParse({ limit: 101 }).success, false);
  assert.equal(notificationFeedQueryInput.safeParse({}).success, true);
  assert.equal(
    notificationFeedQueryInput.safeParse({ unread: false, limit: 20, cursor: "abc" }).success,
    true,
  );
});
