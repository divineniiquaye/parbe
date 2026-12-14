import assert from "node:assert/strict";
import { test } from "node:test";

import { ALL_ROLES, canEditTeam, isOwner, ROLE_LABEL } from "./roles.ts";

test("there are three roles, each with a label", () => {
  assert.deepEqual([...ALL_ROLES], ["owner", "admin", "member"]);
  assert.deepEqual(Object.keys(ROLE_LABEL), ["owner", "admin", "member"]);
});

test("owners and admins edit the team; only owners are owners", () => {
  assert.equal(canEditTeam("owner"), true);
  assert.equal(canEditTeam("admin"), true);
  assert.equal(canEditTeam("member"), false);
  assert.equal(isOwner("owner"), true);
  assert.equal(isOwner("admin"), false);
});
