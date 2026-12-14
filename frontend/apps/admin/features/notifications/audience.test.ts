import assert from "node:assert/strict";
import { test } from "node:test";

import { emptyInboxText, hasNotificationTopics, NO_ROLE_NOTIFICATIONS } from "./audience.ts";

test("cleaners and maintenance have no staff topics (api.md §32.1); every other role has some", () => {
  for (const role of ["owner", "admin", "manager", "support"] as const) {
    assert.equal(hasNotificationTopics(role), true, role);
  }
  for (const role of ["cleaner", "maintenance"] as const) {
    assert.equal(hasNotificationTopics(role), false, role);
  }
});

test("a role without topics reads the contract sentence, and every other role reads the plain empty line", () => {
  assert.equal(NO_ROLE_NOTIFICATIONS, "There are no notifications for your role yet.");
  assert.equal(emptyInboxText("cleaner"), NO_ROLE_NOTIFICATIONS);
  assert.equal(emptyInboxText("maintenance"), NO_ROLE_NOTIFICATIONS);
  assert.equal(emptyInboxText("owner"), "No notifications yet.");
  assert.equal(emptyInboxText("support"), "No notifications yet.");
});
