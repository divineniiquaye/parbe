import assert from "node:assert/strict";
import { test } from "node:test";

import { DEFAULT_NOTIFICATIONS_TAB, notificationsHref, parseNotificationsTab } from "./tabs.ts";

test("the inbox is the default tab, and anything unknown or repeated reads as it", () => {
  assert.equal(DEFAULT_NOTIFICATIONS_TAB, "inbox");
  assert.equal(parseNotificationsTab(undefined), "inbox");
  assert.equal(parseNotificationsTab("nope"), "inbox");
  assert.equal(parseNotificationsTab(["settings", "inbox"]), "inbox");
});

test("settings is reached by ?tab=settings, and the bare page is the inbox", () => {
  assert.equal(parseNotificationsTab("settings"), "settings");
  assert.equal(notificationsHref("inbox"), "/notifications");
  assert.equal(notificationsHref("settings"), "/notifications?tab=settings");
});
