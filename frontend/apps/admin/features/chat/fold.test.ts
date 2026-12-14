import assert from "node:assert/strict";
import { test } from "node:test";

import type { ChatMessage } from "@superhost/validation";

import { chatItemForSeq, foldChatItems } from "./fold.ts";

/*
 * Automatic replies fold (design-tokens.md §8.6). Negative first: a bot answer that does not follow
 * its question is never paired, staff and visitor lines never fold, and only the newest automatic
 * item is open by default.
 */

const ANSWER_BOOK = "11111111-1111-4111-8111-111111111111";
const ANSWER_PAY = "22222222-2222-4222-8222-222222222222";
const GREETING = "Hello. Ask us anything about a stay.";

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

function quickPair(seq: number, question: string, answerId: string, answer: string) {
  return [
    message(seq, { body: question }),
    message(seq + 1, { authorKind: "bot", body: answer, botAnswerId: answerId }),
  ];
}

test("a quick question and its bot answer form one item, paired by botAnswerId and the seq before", () => {
  const items = foldChatItems(
    quickPair(1, "How do I book?", ANSWER_BOOK, "Choose an apartment."),
    GREETING,
  );
  const auto = items.filter((item) => item.kind === "auto");
  const pair = auto.find((item) => item.seq === 1);

  assert.equal(
    items.some((item) => item.kind === "visitor"),
    false,
  );
  assert.equal(pair?.messages.length, 2);
  assert.equal(pair?.header, "AUTOMATIC REPLY · How do I book?");
});

test("a bot answer is not paired with a message that is not the visitor's question", () => {
  // The seq before the answer is staff, not the visitor's question: the answer stands alone.
  const items = foldChatItems(
    [
      message(1, { authorKind: "staff", authorName: "Ama", body: "Hello from Ama" }),
      message(2, { authorKind: "bot", body: "Choose an apartment.", botAnswerId: ANSWER_BOOK }),
    ],
    "",
  );
  const answer = items.find((item) => item.kind === "auto");

  assert.equal(answer?.messages.length, 1);
  assert.equal(answer?.header, "AUTOMATIC REPLY");
  assert.equal(items.filter((item) => item.kind === "staff").length, 1);
});

test("a visitor question with a gap before its answer is not paired", () => {
  const items = foldChatItems(
    [
      message(1, { body: "How do I pay?" }),
      message(3, { authorKind: "bot", body: "Pay online.", botAnswerId: ANSWER_PAY }),
    ],
    "",
  );
  const auto = items.filter((item) => item.kind === "auto");

  assert.equal(auto.length, 1);
  assert.equal(auto[0]?.messages.length, 1);
  assert.equal(items.filter((item) => item.kind === "visitor").length, 1);
});

test("only the newest automatic item is open; older quick answers fold", () => {
  const items = foldChatItems(
    [
      ...quickPair(1, "How do I book?", ANSWER_BOOK, "Choose an apartment."),
      ...quickPair(3, "How do I pay?", ANSWER_PAY, "Pay online."),
    ],
    "",
  );
  const auto = items.filter((item) => item.kind === "auto");

  assert.deepEqual(
    auto.map((item) => item.open),
    [false, true],
  );
});

test("the greeting is open only while the conversation is empty, and folds once anything was sent", () => {
  const empty = foldChatItems([], GREETING);
  assert.equal(empty.length, 1);
  assert.equal(empty[0]?.kind, "auto");
  assert.equal(empty[0]?.open, true);
  assert.equal(empty[0]?.header, "AUTOMATIC REPLY · Welcome");

  const started = foldChatItems([message(1, { body: "Hi there" })], GREETING);
  const greeting = started.find((item) => item.kind === "auto");
  assert.equal(greeting?.open, false);
  assert.equal(greeting?.header, "AUTOMATIC REPLY · Welcome");
});

test("the greeting is not shown at all when there is no greeting text", () => {
  const items = foldChatItems([], "");
  assert.deepEqual(items, []);
});

test("an acknowledgement is open while it is the newest item and folds once something newer exists", () => {
  const acknowledgement = message(2, {
    authorKind: "bot",
    body: "Thanks. We will reply.",
    botAnswerId: null,
  });
  const newest = foldChatItems([message(1, { body: "Hi" }), acknowledgement], "");
  const ack = newest.find((item) => item.kind === "auto" && item.seq === 2);
  assert.equal(ack?.open, true);
  assert.equal(ack?.header, "AUTOMATIC REPLY · Message received");

  const later = foldChatItems(
    [message(1, { body: "Hi" }), acknowledgement, message(3, { body: "Another question" })],
    "",
  );
  const folded = later.find((item) => item.kind === "auto" && item.seq === 2);
  assert.equal(folded?.open, false);
});

test("staff, visitor and system items never fold", () => {
  const items = foldChatItems(
    [
      message(1, { body: "First" }),
      message(2, { body: "Second" }),
      message(3, { authorKind: "staff", authorName: "Ama", body: "Ama here" }),
      message(4, { authorKind: "system", body: "Ama asked to talk to a person." }),
    ],
    GREETING,
  );
  const human = items.filter((item) => item.kind !== "auto");

  assert.deepEqual(
    human.map((item) => item.kind),
    ["visitor", "staff", "system"],
  );
  for (const item of human) {
    assert.equal(item.open, true);
    assert.equal(item.header, null);
  }
});

test("consecutive visitor messages share one item and keep their order", () => {
  const items = foldChatItems(
    [message(1, { body: "Hi" }), message(2, { body: "Is it free?" })],
    "",
  );
  const visitor = items.find((item) => item.kind === "visitor");

  assert.deepEqual(
    visitor?.messages.map((entry) => entry.body),
    ["Hi", "Is it free?"],
  );
});

test("fold items are keyed by their first seq, and the greeting is keyed 0", () => {
  const items = foldChatItems(quickPair(5, "How do I book?", ANSWER_BOOK, "Choose."), GREETING);
  assert.equal(items[0]?.seq, 0);
  assert.equal(items[1]?.seq, 5);
});

test("a message is found in the item that shows it, which is the pill's jump target", () => {
  const items = foldChatItems(
    [
      message(1, { body: "Hi" }),
      message(2, { body: "Again" }),
      message(3, { authorKind: "staff", authorName: "Ama", body: "Ama here" }),
      ...quickPair(4, "How do I pay?", ANSWER_PAY, "Pay online."),
    ],
    "",
  );

  assert.equal(chatItemForSeq(items, 2)?.seq, 1);
  assert.equal(chatItemForSeq(items, 3)?.kind, "staff");
  assert.equal(chatItemForSeq(items, 5)?.seq, 4);
  assert.equal(chatItemForSeq(items, 99), null);
});

test("a staff reply after a visitor question breaks the pair, so the answer stands alone", () => {
  const items = foldChatItems(
    [
      message(1, { body: "How do I pay?" }),
      message(2, { authorKind: "staff", authorName: "Ama", body: "Ama here" }),
      message(3, { authorKind: "bot", body: "Pay online.", botAnswerId: ANSWER_PAY }),
    ],
    "",
  );
  const auto = items.filter((item) => item.kind === "auto");

  assert.equal(auto.length, 1);
  assert.equal(auto[0]?.seq, 3);
  assert.equal(auto[0]?.messages.length, 1);
  assert.equal(items.filter((item) => item.kind === "staff").length, 1);
  assert.equal(items.filter((item) => item.kind === "visitor").length, 1);
});

test("staff lines stay open after a quick answer, and never take an automatic header", () => {
  const items = foldChatItems(
    [
      ...quickPair(1, "How do I book?", ANSWER_BOOK, "Choose an apartment."),
      message(3, { authorKind: "staff", authorName: "Kofi", body: "Happy to help." }),
    ],
    "",
  );
  const staff = items.find((item) => item.kind === "staff");

  assert.equal(staff?.open, true);
  assert.equal(staff?.header, null);
  assert.equal(staff?.messages.length, 1);
});

test("an acknowledgement is never paired with the visitor message before it", () => {
  const items = foldChatItems(
    [
      message(1, { body: "Hi" }),
      message(2, { authorKind: "bot", body: "Thanks. We will reply.", botAnswerId: null }),
    ],
    "",
  );
  const visitor = items.find((item) => item.kind === "visitor");
  const acknowledgement = items.find((item) => item.kind === "auto");

  assert.equal(visitor?.messages.length, 1);
  assert.equal(acknowledgement?.seq, 2);
  assert.equal(acknowledgement?.header, "AUTOMATIC REPLY · Message received");
});
