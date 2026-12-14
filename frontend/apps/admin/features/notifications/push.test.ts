import assert from "node:assert/strict";
import { test } from "node:test";

import { browserState, isIos, pressDecision, pushCardMode, shouldLoadSdk } from "./push.ts";
import type { PushStatus } from "./types.ts";

const ON: PushStatus = {
  available: true,
  appId: "11111111-2222-4333-8444-555555555555",
  active: 0,
};
const OFF: PushStatus = { available: false, appId: null, active: 0 };

test("the card is the switch when push is available, the setup note for an owner, and absent for everyone else", () => {
  assert.equal(pushCardMode(ON, false), "switch");
  assert.equal(pushCardMode(ON, true), "switch");
  assert.equal(pushCardMode(OFF, true), "setup-note");
  assert.equal(pushCardMode(OFF, false), "hidden");
});

test("the SDK never loads for a member without an active subscription until they press the switch", () => {
  assert.equal(shouldLoadSdk(0, false), false, "no subscription and no press: no SDK");
  assert.equal(shouldLoadSdk(1, false), true, "an active subscription loads it on the page");
  assert.equal(shouldLoadSdk(0, true), true, "a press loads it");
});

test("only a press changes the switch into a subscribe or an unsubscribe", () => {
  assert.equal(pressDecision(false, true), "subscribe", "turning on is the user's choice");
  assert.equal(pressDecision(true, false), "unsubscribe");
  assert.equal(pressDecision(false, false), "none");
  assert.equal(pressDecision(true, true), "none");
});

test("the browser state reads the iPhone install gate before support and a denied permission", () => {
  assert.equal(browserState(null), "loading");
  assert.equal(
    browserState({ supported: true, ios: true, standalone: false, permission: "default" }),
    "ios-not-installed",
  );
  assert.equal(
    browserState({ supported: false, ios: false, standalone: false, permission: "unsupported" }),
    "unsupported",
  );
  assert.equal(
    browserState({ supported: true, ios: false, standalone: false, permission: "denied" }),
    "blocked",
  );
  assert.equal(
    browserState({ supported: true, ios: false, standalone: false, permission: "default" }),
    "ready",
  );
});

test("iPhone, iPad and iPadOS desktop mode are iOS; other browsers are not", () => {
  assert.equal(isIos("Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X)", 5), true);
  assert.equal(isIos("Mozilla/5.0 (iPad; CPU OS 17_0 like Mac OS X)", 5), true);
  assert.equal(isIos("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)", 5), true);
  assert.equal(isIos("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)", 0), false);
  assert.equal(isIos("Mozilla/5.0 (X11; Linux x86_64) Firefox/130.0", 0), false);
});
