import assert from "node:assert/strict";
import { test } from "node:test";

import {
  chatBotAnswerInput,
  chatBotAnswerPatch,
  chatCannedReplyInput,
  chatCannedReplyPatch,
  chatContactInput,
  chatContactNameInput,
  chatDetailQueryInput,
  chatListQueryInput,
  chatMessageInput,
  chatQuickReplyCallInput,
  chatQuickReplyInput,
  chatReadInput,
  chatSessionInput,
  chatStaffMessageCallInput,
  chatStaffMessageInput,
} from "./chat.ts";

/*
 * api.md §23.2 body shapes. The negative cases come first: unknown keys, over-long values, an
 * empty message and a contact request with no way to reply are all refused before a server action
 * ever calls the API.
 */

const CLIENT = "00000000-0000-4000-8000-000000000000";

test("unknown keys are rejected by every visitor body", () => {
  assert.equal(chatSessionInput.safeParse({ page: "/", extra: 1 }).success, false);
  assert.equal(
    chatMessageInput.safeParse({ clientId: CLIENT, body: "Hello", extra: 1 }).success,
    false,
  );
  assert.equal(chatQuickReplyInput.safeParse({ clientId: CLIENT, extra: 1 }).success, false);
  assert.equal(
    chatContactInput.safeParse({ name: "Ama", email: "ama@example.com", extra: 1 }).success,
    false,
  );
  assert.equal(chatContactNameInput.safeParse({ name: "Ama", extra: 1 }).success, false);
  assert.equal(chatReadInput.safeParse({ seq: 1, extra: 1 }).success, false);
});

test("a message body is trimmed, needs a character and stops at 2000", () => {
  const valid = chatMessageInput.safeParse({ clientId: CLIENT, body: "  Hello  " });
  assert.equal(valid.success, true);
  assert.equal(valid.data?.body, "Hello");

  assert.equal(chatMessageInput.safeParse({ clientId: CLIENT, body: "   " }).success, false);
  assert.equal(
    chatMessageInput.safeParse({ clientId: CLIENT, body: "x".repeat(2001) }).success,
    false,
  );
  assert.equal(
    chatMessageInput.safeParse({ clientId: CLIENT, body: "x".repeat(2000) }).success,
    true,
  );
});

test("clientId is a uuid and page is at most 300 characters", () => {
  assert.equal(chatMessageInput.safeParse({ clientId: "not-a-uuid", body: "Hi" }).success, false);
  assert.equal(
    chatMessageInput.safeParse({ clientId: CLIENT, body: "Hi", page: "/".repeat(301) }).success,
    false,
  );
  assert.equal(
    chatQuickReplyInput.safeParse({ clientId: CLIENT, page: "/".repeat(301) }).success,
    false,
  );
  assert.equal(chatSessionInput.safeParse({ page: "/".repeat(301) }).success, false);
});

test("a quick reply carries the bot answer id and no other key", () => {
  const valid = chatQuickReplyCallInput.safeParse({ botAnswerId: CLIENT, clientId: CLIENT });
  assert.equal(valid.success, true);
  assert.equal(
    chatQuickReplyCallInput.safeParse({ botAnswerId: "nope", clientId: CLIENT }).success,
    false,
  );
  assert.equal(
    chatQuickReplyCallInput.safeParse({ botAnswerId: CLIENT, clientId: CLIENT, extra: 1 }).success,
    false,
  );
});

test("an anonymous contact request needs an email or a phone", () => {
  assert.equal(chatContactInput.safeParse({ name: "Ama" }).success, false);
  assert.equal(chatContactInput.safeParse({ name: "Ama", email: "", phone: "" }).success, false);
  assert.equal(chatContactInput.safeParse({ name: "Ama", email: "ama@example.com" }).success, true);
  assert.equal(chatContactInput.safeParse({ name: "Ama", phone: "+233241234567" }).success, true);
  assert.equal(chatContactInput.safeParse({ name: "Ama", email: "not-an-email" }).success, false);
  assert.equal(chatContactInput.safeParse({ name: "Ama", phone: "12" }).success, false);
  assert.equal(
    chatContactInput.safeParse({ name: "   ", email: "ama@example.com" }).success,
    false,
  );
});

test("a signed-in contact request sends only a name", () => {
  assert.equal(chatContactNameInput.safeParse({ name: "Ama" }).success, true);
  assert.equal(chatContactNameInput.safeParse({ name: "" }).success, false);
  assert.equal(
    chatContactNameInput.safeParse({ name: "Ama", email: "ama@example.com" }).success,
    false,
  );
});

test("a read sequence is a whole number of zero or more", () => {
  assert.equal(chatReadInput.safeParse({ seq: 0 }).success, true);
  assert.equal(chatReadInput.safeParse({ seq: 12 }).success, true);
  assert.equal(chatReadInput.safeParse({ seq: -1 }).success, false);
  assert.equal(chatReadInput.safeParse({ seq: 1.5 }).success, false);
  assert.equal(chatReadInput.safeParse({ seq: "1" }).success, false);
});

// ---------------------------------------------------------------------------------------------
// Staff bodies (api.md §23.3). Negative first: unknown keys, empty text and out-of-range order.
// ---------------------------------------------------------------------------------------------

test("unknown keys are rejected by every staff body and query", () => {
  assert.equal(
    chatStaffMessageInput.safeParse({ clientId: CLIENT, body: "Hello", extra: 1 }).success,
    false,
  );
  assert.equal(
    chatStaffMessageCallInput.safeParse({
      conversationId: CLIENT,
      clientId: CLIENT,
      body: "Hello",
      extra: 1,
    }).success,
    false,
  );
  assert.equal(
    chatBotAnswerInput.safeParse({ question: "Q", answer: "A", extra: 1 }).success,
    false,
  );
  assert.equal(chatBotAnswerPatch.safeParse({ active: true, extra: 1 }).success, false);
  assert.equal(chatCannedReplyInput.safeParse({ title: "T", body: "B", extra: 1 }).success, false);
  assert.equal(chatCannedReplyPatch.safeParse({ title: "T", extra: 1 }).success, false);
  assert.equal(chatListQueryInput.safeParse({ status: "open", extra: 1 }).success, false);
  assert.equal(chatDetailQueryInput.safeParse({ afterSeq: 1, extra: 1 }).success, false);
});

test("a staff reply needs a conversation, a client id and a non-empty body of at most 2000", () => {
  assert.equal(
    chatStaffMessageCallInput.safeParse({ conversationId: "nope", clientId: CLIENT, body: "Hi" })
      .success,
    false,
  );
  assert.equal(
    chatStaffMessageCallInput.safeParse({ conversationId: CLIENT, clientId: "nope", body: "Hi" })
      .success,
    false,
  );
  assert.equal(
    chatStaffMessageCallInput.safeParse({ conversationId: CLIENT, clientId: CLIENT, body: "  " })
      .success,
    false,
  );
  const valid = chatStaffMessageCallInput.safeParse({
    conversationId: CLIENT,
    clientId: CLIENT,
    body: "  We can help.  ",
  });
  assert.equal(valid.success, true);
  assert.equal(valid.data?.body, "We can help.");
  assert.equal(
    chatStaffMessageCallInput.safeParse({
      conversationId: CLIENT,
      clientId: CLIENT,
      body: "x".repeat(2001),
    }).success,
    false,
  );
});

test("a bot answer has a question of 1..120 and an answer of 1..1000", () => {
  assert.equal(chatBotAnswerInput.safeParse({ question: "", answer: "A" }).success, false);
  assert.equal(
    chatBotAnswerInput.safeParse({ question: "x".repeat(121), answer: "A" }).success,
    false,
  );
  assert.equal(chatBotAnswerInput.safeParse({ question: "Q", answer: "" }).success, false);
  assert.equal(
    chatBotAnswerInput.safeParse({ question: "Q", answer: "x".repeat(1001) }).success,
    false,
  );
  const valid = chatBotAnswerInput.safeParse({ question: "  Q  ", answer: "  A  ", active: false });
  assert.equal(valid.success, true);
  assert.equal(valid.data?.question, "Q");
  assert.equal(valid.data?.answer, "A");
  assert.equal(valid.data?.active, false);
  assert.equal(chatBotAnswerInput.safeParse({ question: "Q", answer: "A" }).success, true);
});

test("a bot answer patch accepts one field and a stored order of 0..999", () => {
  assert.equal(chatBotAnswerPatch.safeParse({}).success, true);
  assert.equal(chatBotAnswerPatch.safeParse({ active: true }).success, true);
  assert.equal(chatBotAnswerPatch.safeParse({ position: 0 }).success, true);
  assert.equal(chatBotAnswerPatch.safeParse({ position: 999 }).success, true);
  assert.equal(chatBotAnswerPatch.safeParse({ position: -1 }).success, false);
  assert.equal(chatBotAnswerPatch.safeParse({ position: 1000 }).success, false);
  assert.equal(chatBotAnswerPatch.safeParse({ position: 1.5 }).success, false);
  assert.equal(chatBotAnswerPatch.safeParse({ answer: "" }).success, false);
});

test("a canned reply has a title of 1..80 and a body of 1..2000", () => {
  assert.equal(chatCannedReplyInput.safeParse({ title: "", body: "B" }).success, false);
  assert.equal(chatCannedReplyInput.safeParse({ title: "x".repeat(81), body: "B" }).success, false);
  assert.equal(chatCannedReplyInput.safeParse({ title: "T", body: "" }).success, false);
  assert.equal(
    chatCannedReplyInput.safeParse({ title: "T", body: "x".repeat(2001) }).success,
    false,
  );
  assert.equal(chatCannedReplyInput.safeParse({ title: " T ", body: " B " }).success, true);
  assert.equal(chatCannedReplyPatch.safeParse({ body: "B" }).success, true);
  assert.equal(chatCannedReplyPatch.safeParse({ position: 1000 }).success, false);
});

test("the inbox query takes only the API's statuses and a bounded search", () => {
  for (const status of ["waiting", "open", "closed", "all"] as const) {
    assert.equal(chatListQueryInput.safeParse({ status }).success, true);
  }
  assert.equal(chatListQueryInput.safeParse({ status: "new" }).success, false);
  assert.equal(chatListQueryInput.safeParse({ q: "x".repeat(121) }).success, false);
  assert.equal(chatListQueryInput.safeParse({ limit: 0 }).success, false);
  assert.equal(chatListQueryInput.safeParse({ limit: 201 }).success, false);
  assert.equal(chatListQueryInput.safeParse({ limit: 200 }).success, true);
});

test("the detail query afterSeq is zero or more and limit is 1..200", () => {
  assert.equal(chatDetailQueryInput.safeParse({}).success, true);
  assert.equal(chatDetailQueryInput.safeParse({ afterSeq: 0 }).success, true);
  assert.equal(chatDetailQueryInput.safeParse({ afterSeq: -1 }).success, false);
  assert.equal(chatDetailQueryInput.safeParse({ limit: 0 }).success, false);
  assert.equal(chatDetailQueryInput.safeParse({ limit: 201 }).success, false);
});

test("the contact name is 1 to 120 characters and the reply channel rule is unchanged", () => {
  assert.equal(chatContactInput.safeParse({ name: "", email: "ama@example.com" }).success, false);
  assert.equal(
    chatContactInput.safeParse({ name: "a".repeat(120), email: "ama@example.com" }).success,
    true,
  );
  assert.equal(
    chatContactInput.safeParse({ name: "a".repeat(121), email: "ama@example.com" }).success,
    false,
  );
  // Both channels given is fine; neither is refused whatever the name.
  assert.equal(
    chatContactInput.safeParse({ name: "Ama", email: "ama@example.com", phone: "+233241234567" })
      .success,
    true,
  );
  assert.equal(chatContactInput.safeParse({ name: "Ama", email: "", phone: "" }).success, false);
});
