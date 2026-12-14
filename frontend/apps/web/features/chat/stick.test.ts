import assert from "node:assert/strict";
import { test } from "node:test";

import { INITIAL_STICK, isNearBottom, NEAR_BOTTOM_PX, stickStep } from "./stick.ts";

/*
 * The log follows new content only while the reader is within 80 px of the bottom (design-tokens.md
 * §8.6). Negative first: a reader who scrolled up is never yanked down by a staff or bot frame.
 */

test("the threshold is 80 px and inclusive", () => {
  assert.equal(NEAR_BOTTOM_PX, 80);
  assert.equal(isNearBottom(80), true);
  assert.equal(isNearBottom(81), false);
  assert.equal(isNearBottom(0), true);
});

test("new content while the reader is scrolled up shows the pill and does not scroll", () => {
  const step = stickStep(INITIAL_STICK, {
    type: "content",
    firstNewSeq: 5,
    autoStartSeq: null,
    own: false,
    initial: false,
    atBottom: false,
  });

  assert.equal(step.state.unseenSeq, 5);
  assert.equal(step.scroll, null);
});

test("the pill keeps the first unseen message, not the newest", () => {
  const first = stickStep(INITIAL_STICK, {
    type: "content",
    firstNewSeq: 5,
    autoStartSeq: null,
    own: false,
    initial: false,
    atBottom: false,
  });
  const second = stickStep(first.state, {
    type: "content",
    firstNewSeq: 7,
    autoStartSeq: null,
    own: false,
    initial: false,
    atBottom: false,
  });

  assert.equal(second.state.unseenSeq, 5);
});

test("the pill hides once the reader is back within 80 px of the bottom", () => {
  const away = stickStep(INITIAL_STICK, {
    type: "content",
    firstNewSeq: 5,
    autoStartSeq: null,
    own: false,
    initial: false,
    atBottom: false,
  });

  const stillAway = stickStep(away.state, { type: "scrolled", atBottom: isNearBottom(81) });
  assert.equal(stillAway.state.unseenSeq, 5);

  const back = stickStep(away.state, { type: "scrolled", atBottom: isNearBottom(80) });
  assert.equal(back.state.unseenSeq, null);
});

test("an own send always scrolls to the bottom, even when the reader is scrolled up", () => {
  const step = stickStep(
    { unseenSeq: 4 },
    {
      type: "content",
      firstNewSeq: 6,
      autoStartSeq: null,
      own: true,
      initial: false,
      atBottom: false,
    },
  );

  assert.deepEqual(step.scroll, { kind: "bottom" });
  assert.equal(step.state.unseenSeq, null);
});

test("a new automatic answer scrolls so its first line is at the top of the log", () => {
  const step = stickStep(INITIAL_STICK, {
    type: "content",
    firstNewSeq: 3,
    autoStartSeq: 3,
    own: true,
    initial: false,
    atBottom: true,
  });

  assert.deepEqual(step.scroll, { kind: "item", seq: 3 });
});

test("a reader at the bottom follows a new staff message", () => {
  const step = stickStep(INITIAL_STICK, {
    type: "content",
    firstNewSeq: 8,
    autoStartSeq: null,
    own: false,
    initial: false,
    atBottom: true,
  });

  assert.deepEqual(step.scroll, { kind: "bottom" });
  assert.equal(step.state.unseenSeq, null);
});

test("the first load of a conversation opens at the bottom, not at an automatic answer", () => {
  const step = stickStep(INITIAL_STICK, {
    type: "content",
    firstNewSeq: 1,
    autoStartSeq: 2,
    own: false,
    initial: true,
    atBottom: true,
  });

  assert.deepEqual(step.scroll, { kind: "bottom" });
});

test("tapping the pill clears it", () => {
  const away = stickStep(INITIAL_STICK, {
    type: "content",
    firstNewSeq: 5,
    autoStartSeq: null,
    own: false,
    initial: false,
    atBottom: false,
  });

  assert.equal(stickStep(away.state, { type: "jumped" }).state.unseenSeq, null);
});
