import assert from "node:assert/strict";
import { test } from "node:test";

import { DEFAULT_ADMIN_NEXT, safeAdminNext } from "./next-path.ts";

test("a same-origin path survives, including its query", () => {
  assert.equal(safeAdminNext("/reservations?tab=requests"), "/reservations?tab=requests");
  assert.equal(safeAdminNext("/settings/integrations"), "/settings/integrations");
});

test("anything that leaves this origin becomes the dashboard", () => {
  for (const value of [
    "https://evil.example/x",
    "//evil.example",
    "/\\evil.example",
    "javascript:alert(1)",
    "",
    null,
    undefined,
    "/x".repeat(600),
  ]) {
    assert.equal(safeAdminNext(value), DEFAULT_ADMIN_NEXT, String(value));
  }
});
