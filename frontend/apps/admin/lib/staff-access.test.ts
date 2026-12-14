import assert from "node:assert/strict";
import { test } from "node:test";

import { staffAccessPath } from "./staff-access.ts";

const user = {
  id: "u0000000-0000-4000-8000-000000000001",
  authUserId: "auth-user-1",
  email: "invited@example.com",
  name: "Invited",
  emailVerified: true,
};

test("a pending invitation goes to onboarding", () => {
  assert.equal(staffAccessPath({ user, pendingInvitations: 1 }, undefined), "/onboarding");
  assert.equal(staffAccessPath({ user, pendingInvitations: 3 }, undefined), "/onboarding");
});

test("no invitation means no staff access", () => {
  assert.equal(staffAccessPath({ user, pendingInvitations: 0 }, undefined), "/no-access");
  assert.equal(staffAccessPath({ user, pendingInvitations: 0 }, user.id), "/no-access");
});

test("after one attempt a still-pending invitation shows no access, so there is no loop", () => {
  assert.equal(staffAccessPath({ user, pendingInvitations: 1 }, user.id), "/no-access");
});

test("another account's attempt on the same browser does not block this one", () => {
  const other = "u0000000-0000-4000-8000-000000000002";
  assert.equal(staffAccessPath({ user, pendingInvitations: 1 }, other), "/onboarding");
});
