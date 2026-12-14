import assert from "node:assert/strict";
import { test } from "node:test";

import { canSend, composerKeyDecision } from "./composer-keys.ts";

/*
 * The reply composer's keys (design-tokens.md §8.6, §8.8). Negative first: an IME-composing Enter
 * never sends, and an empty or whitespace-only body never sends. Enter alone sends, Shift+Enter is
 * a new line and never a send.
 */

const ENTER = { key: "Enter", shiftKey: false, isComposing: false };

test("an IME-composing Enter does not send and is not prevented, so the IME keeps the key", () => {
  assert.deepEqual(composerKeyDecision({ ...ENTER, isComposing: true }, "Akwaaba"), {
    preventDefault: false,
    send: false,
  });
});

test("Safari reports an IME commit as keyCode 229, which does not send either", () => {
  assert.deepEqual(composerKeyDecision({ ...ENTER, keyCode: 229 }, "Akwaaba"), {
    preventDefault: false,
    send: false,
  });
});

test("an empty body does not send, and Enter does not add a line", () => {
  assert.deepEqual(composerKeyDecision(ENTER, ""), { preventDefault: true, send: false });
});

test("a whitespace-only body does not send", () => {
  assert.deepEqual(composerKeyDecision(ENTER, "   \n\t "), { preventDefault: true, send: false });
  assert.equal(canSend("   \n\t "), false);
  assert.equal(canSend(""), false);
});

test("Shift+Enter adds a line and never sends", () => {
  assert.deepEqual(composerKeyDecision({ ...ENTER, shiftKey: true }, "Hello"), {
    preventDefault: false,
    send: false,
  });
});

test("Enter sends a non-blank body and prevents the browser's line break", () => {
  assert.deepEqual(composerKeyDecision(ENTER, "Hello"), { preventDefault: true, send: true });
  assert.equal(canSend("Hello"), true);
});

test("keys other than Enter do nothing", () => {
  assert.deepEqual(composerKeyDecision({ ...ENTER, key: "a" }, "Hello"), {
    preventDefault: false,
    send: false,
  });
});
