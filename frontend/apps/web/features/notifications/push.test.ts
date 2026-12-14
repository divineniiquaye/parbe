import assert from "node:assert/strict";
import { test } from "node:test";

import {
  browserState,
  initialChecked,
  isIos,
  pressDecision,
  pushCardVisible,
  shouldLoadSdk,
  switchState,
} from "./push.ts";

/*
 * Browser push on the website (providers.md §11.5, design-tokens.md §9.5). The negative cases come
 * first: no SDK and no subscription for a guest who never turned push on, a subscription is made only
 * by a press of the switch, and a browser that cannot show notifications never gets the switch.
 */

test("the OneSignal SDK does not load for a guest who never turned push on", () => {
  assert.equal(shouldLoadSdk(0, false), false);
  assert.equal(shouldLoadSdk(1, false), true, "a subscription already on this account");
  assert.equal(shouldLoadSdk(0, true), true, "the guest pressed the switch");
});

test("no card without push for this guest, so no SDK is needed to show one", () => {
  const APP = "0b0b1d8e-2f3a-4c5d-9e8f-7a6b5c4d3e2f";
  assert.equal(pushCardVisible({ available: false, appId: null, active: 0 }), false);
  assert.equal(pushCardVisible({ available: true, appId: null, active: 0 }), false);
  assert.equal(pushCardVisible({ available: false, appId: APP, active: 0 }), false);
  assert.equal(pushCardVisible({ available: true, appId: APP, active: 0 }), true);
});

test("a press is the only thing that subscribes, and a load never does", () => {
  assert.equal(pressDecision(false, false), "none");
  assert.equal(pressDecision(true, true), "none", "a re-render with the same value does nothing");
  assert.equal(pressDecision(false, true), "subscribe");
  assert.equal(pressDecision(true, false), "unsubscribe");
});

test("the switch waits for the browser when the guest has a subscription, otherwise it is off", () => {
  assert.equal(initialChecked(0), false, "no subscription: off at once, no SDK wait");
  assert.equal(initialChecked(2), null, "a subscription: wait for this browser to be read");
  assert.equal(switchState(null), "loading");
  assert.equal(switchState(true), "on");
  assert.equal(switchState(false), "off");
});

test("a browser that cannot show notifications is told so before anything else", () => {
  assert.equal(browserState(null), "loading");
  assert.equal(
    browserState({ supported: true, ios: true, standalone: false, permission: "granted" }),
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

test("iPhone, iPad and iPadOS are detected, a desktop Mac is not", () => {
  assert.equal(isIos("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)", 5), true);
  assert.equal(isIos("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)", 5), true);
  assert.equal(isIos("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)", 0), false);
  assert.equal(isIos("Mozilla/5.0 (X11; Linux x86_64)", 0), false);
});
