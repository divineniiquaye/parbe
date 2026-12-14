import assert from "node:assert/strict";
import { test } from "node:test";

import { activeMembership } from "./active-org.ts";

const first = {
  orgId: "11111111-1111-4111-8111-111111111111",
  orgName: "First",
  role: "owner" as const,
};
const second = {
  orgId: "22222222-2222-4222-8222-222222222222",
  orgName: "Second",
  role: "member" as const,
};

test("the cookie's org wins when the caller is a member of it", () => {
  assert.equal(activeMembership([first, second], second.orgId), second);
});

test("without a valid cookie the first membership is used", () => {
  assert.equal(activeMembership([first, second], undefined), first);
  assert.equal(activeMembership([first, second], "33333333-3333-4333-8333-333333333333"), first);
});

test("no memberships means no active org", () => {
  assert.equal(activeMembership([], undefined), undefined);
});
