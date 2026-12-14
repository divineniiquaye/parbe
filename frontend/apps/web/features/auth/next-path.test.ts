import assert from "node:assert/strict";
import { test } from "node:test";

import { DEFAULT_NEXT, safeNextPath } from "./next-path.ts";

test("a local path is kept as it was asked for", () => {
  assert.equal(safeNextPath("/account?tab=sessions"), "/account?tab=sessions");
  assert.equal(safeNextPath(["/account"]), "/account");
});

test("anything that could leave the site falls back to the account page", () => {
  for (const raw of ["https://evil.example", "//evil.example", "/\\evil.example", "account", ""]) {
    assert.equal(safeNextPath(raw), DEFAULT_NEXT, raw);
  }
  assert.equal(safeNextPath(undefined), DEFAULT_NEXT);
  assert.equal(safeNextPath("/a\nb"), DEFAULT_NEXT, "control characters");
});

test("the auth pages are never a destination, so sign-in cannot loop", () => {
  assert.equal(safeNextPath("/sign-in"), DEFAULT_NEXT);
  assert.equal(safeNextPath("/sign-up?email=a@b.c"), DEFAULT_NEXT);
  assert.equal(safeNextPath("/verify?email=a@b.c"), DEFAULT_NEXT);
});
