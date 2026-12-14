import assert from "node:assert/strict";
import { test } from "node:test";

import { activeMembership } from "./active-org.ts";

const personal = {
  orgId: "p0000000-0000-4000-8000-000000000001",
  orgName: "Me's Stays",
  role: "owner",
  isPersonal: true,
} as const;
const shared = {
  orgId: "s0000000-0000-4000-8000-000000000002",
  orgName: "Coastline",
  role: "cleaner",
  isPersonal: false,
} as const;
const other = {
  orgId: "o0000000-0000-4000-8000-000000000003",
  orgName: "Elsewhere",
  role: "owner",
  isPersonal: false,
} as const;

test("a cookie naming a membership wins", () => {
  assert.equal(activeMembership([personal, shared], shared.orgId), shared);
  assert.equal(activeMembership([shared, other], other.orgId), other);
});

test("a cookie that is not a membership is ignored, not trusted", () => {
  const forged = "11111111-2222-4333-8444-555555555555";
  assert.equal(activeMembership([personal, shared], forged), shared);
});

test("without a usable cookie, the first non-personal org is active", () => {
  assert.equal(activeMembership([personal, shared], undefined), shared);
  assert.equal(activeMembership([personal, shared], "nope"), shared);
});

test("a personal-only caller gets the personal org", () => {
  assert.equal(activeMembership([personal], undefined), personal);
});

test("no memberships means no active org", () => {
  assert.equal(activeMembership([], "anything"), undefined);
});
