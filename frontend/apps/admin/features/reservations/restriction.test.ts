import assert from "node:assert/strict";
import { test } from "node:test";

import { restrictionSentence } from "./restriction.ts";

/* design-tokens.md §8.8: the pill's sentence names the restriction and asks staff to review. */

test("a banned guest's banner says banned, not suspended", () => {
  assert.equal(
    restrictionSentence("banned"),
    "This guest is banned from new bookings. Review this booking.",
  );
});

test("a suspended guest's banner names the suspension", () => {
  assert.equal(
    restrictionSentence("suspended"),
    "This guest is suspended from new bookings. Review this booking.",
  );
});

test("neither sentence leaks a reason, a date or the guest-facing neutral wording", () => {
  for (const kind of ["banned", "suspended"] as const) {
    const sentence = restrictionSentence(kind);
    assert.doesNotMatch(sentence, /20\d\d|reason|suspended until|banned until/i);
    assert.doesNotMatch(
      sentence,
      /We cannot take a booking request|Please contact us about this booking/,
    );
  }
});
