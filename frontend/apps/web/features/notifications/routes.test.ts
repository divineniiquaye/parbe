import assert from "node:assert/strict";
import { test } from "node:test";

import {
  GUEST_NOTIFICATIONS,
  GUEST_NOTIFICATIONS_READ,
  GUEST_PREFERENCES,
  GUEST_PUSH,
  GUEST_PUSH_SUBSCRIPTIONS,
  guestPushSubscriptionPath,
} from "./routes.ts";

/*
 * A guest sees only the routes the contract gives a guest (api.md §32.6 to §32.8): the guest feed, its
 * read, the guest preferences and push. Staff and internal
 * routes are not reachable from this feature, and a subscription id is encoded, never a path.
 */

test("every route this feature calls is a guest route under the guest prefix", () => {
  for (const path of [
    GUEST_NOTIFICATIONS,
    GUEST_NOTIFICATIONS_READ,
    GUEST_PREFERENCES,
    GUEST_PUSH,
    GUEST_PUSH_SUBSCRIPTIONS,
  ]) {
    assert.match(path, /^\/v1\/guest\//, path);
    assert.doesNotMatch(path, /\/v1\/notifications|\/v1\/integrations|internal/);
  }
});

test("a subscription id cannot change the path it is sent to", () => {
  assert.equal(
    guestPushSubscriptionPath("0b0b1d8e-2f3a-4c5d-9e8f-7a6b5c4d3e2f"),
    "/v1/guest/push-subscriptions/0b0b1d8e-2f3a-4c5d-9e8f-7a6b5c4d3e2f",
  );
  assert.equal(
    guestPushSubscriptionPath("../../v1/notifications"),
    "/v1/guest/push-subscriptions/..%2F..%2Fv1%2Fnotifications",
  );
});
