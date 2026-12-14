import assert from "node:assert/strict";
import { test } from "node:test";

import { filterFormKey } from "./filter-form-key.ts";

test("the key is stable while the query and the clear count stay the same", () => {
  assert.equal(
    filterFormKey("from=2026-11-13&to=2026-11-17", 0),
    filterFormKey("from=2026-11-13&to=2026-11-17", 0),
  );
});

test("a new query gives a new key, so a soft navigation remounts the filters", () => {
  assert.notEqual(filterFormKey("from=2026-11-13&to=2026-11-17", 0), filterFormKey("", 0));
});

test("Clear gives a new key even when the query was already empty (the regression)", () => {
  // Before the fix, a range picked but not applied survived Clear on the bare URL, because nothing
  // remounted the form. The clear count is what makes the key change in that case.
  assert.notEqual(filterFormKey("", 0), filterFormKey("", 1));
});
