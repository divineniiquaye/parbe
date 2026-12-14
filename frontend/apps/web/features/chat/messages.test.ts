import assert from "node:assert/strict";
import { test } from "node:test";

import type { ChatMessage } from "@superhost/validation";

import {
  arrivalReadSeq,
  chatTime,
  hasFreeTextVisitorMessage,
  latestSeq,
  mergeChatMessages,
} from "./messages.ts";

/*
 * The socket and the poll deliver the same message (api.md §24.2–§24.3): the log must never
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

test("the latest sequence drives resume and afterSeq", () => {
  assert.equal(latestSeq([]), 0);
  assert.equal(latestSeq([message(9), message(2)]), 9);
  assert.equal(latestSeq(mergeChatMessages([message(7)], [message(8), message(7)])), 8);
});

test("a time renders as HH:MM and an invalid value renders nothing", () => {
  assert.match(chatTime("2026-12-02T10:04:00Z"), /^\d{2}:\d{2}$/);
  assert.equal(chatTime("not a date"), "");
});

test("a poll that brings a staff or bot reply marks it read only when the reader is in view", () => {
  const arrivals = [
    message(4, { authorKind: "staff", authorName: "Ama" }),
    message(5, { authorKind: "bot" }),
  ];

  // The view check is mocked: the reader is scrolled up, so nothing is read.
  assert.equal(arrivalReadSeq(arrivals, { hidden: false, inView: false }), null);
  assert.equal(arrivalReadSeq(arrivals, { hidden: false, inView: true }), 5);
});

test("a poll that brings only a staff reply marks it read up to that reply when in view", () => {
  const arrivals = [message(4, { authorKind: "staff", authorName: "Ama" })];
  assert.equal(arrivalReadSeq(arrivals, { hidden: false, inView: false }), null);
  assert.equal(arrivalReadSeq(arrivals, { hidden: false, inView: true }), 4);
});

test("a free-text visitor message is one that no bot answer follows", () => {
  const ANSWER = "11111111-1111-4111-8111-111111111111";
  const question = message(1, { body: "How do I book?" });
  const answer = message(2, { authorKind: "bot", body: "Choose.", botAnswerId: ANSWER });

  // A quick question is followed by its bot answer: it does not count.
  assert.equal(hasFreeTextVisitorMessage([question, answer]), false);
  // A typed message, even followed by a staff reply, counts.
  assert.equal(
    hasFreeTextVisitorMessage([
      message(1, { body: "Is it free?" }),
      message(2, { authorKind: "staff" }),
    ]),
    true,
  );
  assert.equal(hasFreeTextVisitorMessage([]), false);
  assert.equal(hasFreeTextVisitorMessage([message(1, { authorKind: "staff" })]), false);
});

test("a hidden tab never marks a reply read, even when the reader was at the bottom", () => {
  const arrivals = [message(4, { authorKind: "staff", authorName: "Ama" })];
  assert.equal(arrivalReadSeq(arrivals, { hidden: true, inView: true }), null);
});

test("the reader's own messages and empty polls are never read receipts", () => {
  assert.equal(
    arrivalReadSeq([message(3, { body: "Is it free?" })], { hidden: false, inView: true }),
    null,
  );
  assert.equal(arrivalReadSeq([], { hidden: false, inView: true }), null);
});
