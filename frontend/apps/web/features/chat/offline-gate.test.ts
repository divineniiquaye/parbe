import assert from "node:assert/strict";
import { test } from "node:test";

import {
  type GateContext,
  IDLE_GATE,
  needsOfflineContact,
  stepOfflineGate,
} from "./offline-gate.ts";

/*
 * The offline contact gate (design-tokens.md §8.6): an anonymous visitor with no stored contact,
 * sending a free-text message while nobody is online, is asked for a name and a way to reply. It is
 * asked once per conversation: the first free-text send. The message is held, never lost. Negative
 * first: quick questions, signed-in guests, a stored contact, an online team, a session that has not
 * loaded yet, and every send after the first never see the gate.
 */

const ANONYMOUS: GateContext = {
  sessionLoaded: true,
  signedIn: false,
  hasContact: false,
  staffOnline: false,
  hasFreeText: false,
};

function submit(state: typeof IDLE_GATE, body: string, context: GateContext = ANONYMOUS) {
  return stepOfflineGate(state, { type: "submit", body, quick: false, context });
}

test("an anonymous visitor with no contact and nobody online is asked before a free-text send", () => {
  assert.equal(needsOfflineContact(ANONYMOUS), true);

  const step = submit(IDLE_GATE, "Is the flat free on Friday?");
  assert.equal(step.send, null);
  assert.equal(step.state.held, "Is the flat free on Friday?");
});

test("a missing staffOnline field counts as nobody online", () => {
  const context = {
    sessionLoaded: true,
    signedIn: false,
    hasContact: false,
    hasFreeText: false,
  } as unknown as GateContext;
  assert.equal(needsOfflineContact(context), true);
});

test("the gate is not applied until the session has loaded", () => {
  const context = { ...ANONYMOUS, sessionLoaded: false };
  assert.equal(needsOfflineContact(context), false);

  const step = submit(IDLE_GATE, "Hello", context);
  assert.equal(step.state.held, null);
  assert.equal(step.send, "Hello");
});

test("a quick question never triggers the gate", () => {
  const step = stepOfflineGate(IDLE_GATE, {
    type: "submit",
    body: "How do I book?",
    quick: true,
    context: ANONYMOUS,
  });
  assert.equal(step.state.held, null);
  assert.equal(step.send, "How do I book?");
});

test("a signed-in guest never sees the gate", () => {
  const context = { ...ANONYMOUS, signedIn: true };
  assert.equal(needsOfflineContact(context), false);
  const step = submit(IDLE_GATE, "Hello", context);
  assert.equal(step.state.held, null);
  assert.equal(step.send, "Hello");
});

test("a visitor whose conversation already has a contact never sees the gate", () => {
  const context = { ...ANONYMOUS, hasContact: true };
  assert.equal(needsOfflineContact(context), false);
});

test("staffOnline true never shows the gate", () => {
  const context = { ...ANONYMOUS, staffOnline: true };
  assert.equal(needsOfflineContact(context), false);
  const step = submit(IDLE_GATE, "Hello", context);
  assert.equal(step.send, "Hello");
});

test("a conversation that already has a free-text message from this visitor never shows the gate", () => {
  // A reload loses the client's memory; the server's messages still say the question was asked.
  const context = { ...ANONYMOUS, hasFreeText: true };
  assert.equal(needsOfflineContact(context), false);
  assert.equal(submit(IDLE_GATE, "Second question", context).send, "Second question");
});

test("send without details sends the held message unchanged, and the hold ends only once it is sent", () => {
  const held = submit(IDLE_GATE, "Is the flat free?").state;

  const sending = stepOfflineGate(held, { type: "without-details" });
  assert.equal(sending.send, "Is the flat free?");
  assert.equal(sending.state.held, "Is the flat free?");

  const done = stepOfflineGate(sending.state, { type: "sent" });
  assert.equal(done.state.held, null);
});

test("after send without details, the next send goes straight through", () => {
  const held = submit(IDLE_GATE, "Is the flat free?").state;
  const sent = stepOfflineGate(stepOfflineGate(held, { type: "without-details" }).state, {
    type: "sent",
  }).state;

  // The server does not yet report the free-text message (hasFreeText stays false here).
  const next = submit(sent, "Any parking?");
  assert.equal(next.state.held, null);
  assert.equal(next.send, "Any parking?");
});

test("after cancel, the next Send sends", () => {
  const held = submit(IDLE_GATE, "Is the flat free?").state;
  const cancelled = stepOfflineGate(held, { type: "cancel" });
  assert.equal(cancelled.state.held, null);
  assert.equal(cancelled.send, null);

  const next = submit(cancelled.state, "Is the flat free?");
  assert.equal(next.state.held, null);
  assert.equal(next.send, "Is the flat free?");
});

test("a successful free-text send ends the gate for the rest of the conversation", () => {
  // Staff were online for the first message, so no form was held; they go offline afterwards.
  const first = submit(IDLE_GATE, "Hello", { ...ANONYMOUS, staffOnline: true });
  assert.equal(first.send, "Hello");
  const after = stepOfflineGate(first.state, { type: "sent" }).state;

  const later = submit(after, "Still there?");
  assert.equal(later.state.held, null);
  assert.equal(later.send, "Still there?");
});

test("saving the contact sends the held message", () => {
  const held = submit(IDLE_GATE, "Is the flat free?").state;

  const step = stepOfflineGate(held, { type: "saved" });
  assert.equal(step.send, "Is the flat free?");
  assert.equal(step.state.held, "Is the flat free?");
});

test("cancelling the form drops the hold without sending anything", () => {
  const held = submit(IDLE_GATE, "Is the flat free?").state;

  const step = stepOfflineGate(held, { type: "cancel" });
  assert.equal(step.state.held, null);
  assert.equal(step.send, null);
});

test("saving or skipping without a held message sends nothing", () => {
  assert.equal(stepOfflineGate(IDLE_GATE, { type: "saved" }).send, null);
  assert.equal(stepOfflineGate(IDLE_GATE, { type: "without-details" }).send, null);
});
