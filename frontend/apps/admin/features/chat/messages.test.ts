import assert from "node:assert/strict";
import { test } from "node:test";

import type { ChatMessage } from "@superhost/validation";

import {
  chatTime,
  conversationName,
  latestSeq,
  mergeChatMessages,
  staffLineLabel,
  waitTime,
} from "./messages.ts";
import { parseChatTab } from "./types.ts";

/*
 * The socket and the poll deliver the same message (api.md §24.2–§24.3): the thread must never
 * repeat or reorder one. Negative first: out-of-order and duplicate input comes out once, ascending.
 */

function message(seq: number, overrides: Partial<ChatMessage> = {}): ChatMessage {
  return {
    id: 100 + seq,
    seq,
    authorKind: "visitor",
    authorName: null,
    body: `Message ${seq}`,
    botAnswerId: null,
    clientId: null,
    createdAt: "2026-12-02T10:00:00Z",
    ...overrides,
  };
}

test("a message delivered by both socket and poll appears once, in seq order", () => {
  const polled = [message(1), message(2), message(3)];
  const live = [message(4), message(3), message(2)];
  const merged = mergeChatMessages(polled, live);

  assert.deepEqual(
    merged.map((entry) => entry.seq),
    [1, 2, 3, 4],
  );
  assert.equal(merged.length, 4);
});

test("out-of-order input is sorted ascending and no sequence is dropped", () => {
  const merged = mergeChatMessages([message(5), message(1)], [message(3), message(2), message(4)]);
  assert.deepEqual(
    merged.map((entry) => entry.seq),
    [1, 2, 3, 4, 5],
  );
});

test("the latest sequence drives watch and afterSeq", () => {
  assert.equal(latestSeq([]), 0);
  assert.equal(latestSeq([message(9), message(2)]), 9);
  assert.equal(latestSeq(mergeChatMessages([message(7)], [message(8), message(7)])), 8);
});

test("a staff line is labelled with the first name only, never a blank or a full name", () => {
  // Negative first: a blank or missing name falls back to STAFF, and a full name shows its first word.
  assert.equal(staffLineLabel(null), "STAFF · EBAAR HOMES");
  assert.equal(staffLineLabel("   "), "STAFF · EBAAR HOMES");
  assert.equal(staffLineLabel("Kofi"), "KOFI · EBAAR HOMES");
  assert.equal(staffLineLabel("  Ama Mensah "), "AMA · EBAAR HOMES");
});

test("a time renders as HH:MM and an invalid value renders nothing", () => {
  assert.match(chatTime("2026-12-02T10:04:00Z"), /^\d{2}:\d{2}$/);
  assert.equal(chatTime("not a date"), "");
});

test("the waiting time is minutes under an hour, then hours and days, never negative", () => {
  const now = new Date("2026-12-02T12:00:00Z");

  assert.equal(waitTime(null, now), "");
  assert.equal(waitTime("not a date", now), "");
  assert.equal(waitTime("2026-12-02T12:00:00Z", now), "0M");
  assert.equal(waitTime("2026-12-02T11:59:30Z", now), "0M");
  assert.equal(waitTime("2026-12-02T11:55:00Z", now), "5M");
  assert.equal(waitTime("2026-12-02T10:48:00Z", now), "1H 12M");
  assert.equal(waitTime("2026-12-02T11:00:00Z", now), "1H");
  assert.equal(waitTime("2026-11-30T09:00:00Z", now), "2D 3H");
  assert.equal(
    waitTime("2026-12-02T12:05:00Z", now),
    "0M",
    "a future instant never reads negative",
  );
});

test("an unknown or missing status opens Waiting, the first tab", () => {
  assert.equal(parseChatTab(undefined), "waiting");
  assert.equal(parseChatTab("nope"), "waiting");
  assert.equal(parseChatTab(["open", "closed"]), "open");
  assert.equal(parseChatTab("closed"), "closed");
  assert.equal(parseChatTab("waiting"), "waiting");
});

test("a row names the contact, then the guest, then Visitor", () => {
  assert.equal(conversationName("Ama", "Ama Mensah"), "Ama");
  assert.equal(conversationName(null, "Ama Mensah"), "Ama Mensah");
  assert.equal(conversationName("   ", null), "Visitor");
  assert.equal(conversationName(undefined, undefined), "Visitor");
});
