import assert from "node:assert/strict";
import { test } from "node:test";

import { statusView } from "./booking-status.ts";

test("a live request points at Requested and says the dates are held", () => {
  const view = statusView({ status: "tentative", cancelledBy: null, cancelReason: "" });
  assert.equal(view.step, 0);
  assert.match(view.sentence, /held/);
});

test("confirmed and staying move the timeline on", () => {
  assert.equal(statusView({ status: "confirmed", cancelledBy: null, cancelReason: "" }).step, 1);
  assert.equal(statusView({ status: "checked_in", cancelledBy: null, cancelReason: "" }).step, 2);
  assert.equal(statusView({ status: "checked_out", cancelledBy: null, cancelReason: "" }).step, 3);
});

test("an expired hold is its own sentence, by guest and by the sweep", () => {
  const view = statusView({ status: "expired", cancelledBy: null, cancelReason: "" });
  assert.equal(view.step, -1);
  assert.match(view.sentence, /already expired/);
  const swept = statusView({
    status: "cancelled",
    cancelledBy: "system",
    cancelReason: "hold_expired",
  });
  assert.match(swept.sentence, /expired/);
});

test("who cancelled is not guessed", () => {
  assert.match(
    statusView({ status: "cancelled", cancelledBy: "guest", cancelReason: "" }).sentence,
    /^You cancelled/,
  );
  assert.match(
    statusView({ status: "cancelled", cancelledBy: "staff", cancelReason: "" }).sentence,
    /^We could not confirm/,
  );
});

test("a staff decline shows the reason the guest was sent", () => {
  const view = statusView({
    status: "cancelled",
    cancelledBy: "staff",
    cancelReason: "The flat needs maintenance those days.",
  });
  assert.match(view.sentence, /needs maintenance/);
  assert.equal(view.step, -1);
});
