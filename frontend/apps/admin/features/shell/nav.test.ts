import assert from "node:assert/strict";
import { test } from "node:test";

import type { StaffRole } from "../../lib/roles.ts";
import { NAV, navFor } from "./nav.ts";

test("the sidebar has four entries, in this order", () => {
  assert.deepEqual(
    NAV.map((entry) => entry.key),
    ["dashboard", "team", "audit", "settings"],
  );
});

test("members see the dashboard and settings only", () => {
  assert.deepEqual(
    navFor("member").map((entry) => entry.key),
    ["dashboard", "settings"],
  );
});

test("owners and admins also see the team and the audit log", () => {
  for (const role of ["owner", "admin"] as const satisfies readonly StaffRole[]) {
    assert.deepEqual(
      navFor(role).map((entry) => entry.key),
      ["dashboard", "team", "audit", "settings"],
    );
  }
});
