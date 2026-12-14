import assert from "node:assert/strict";
import { test } from "node:test";

import { VISIT_PATH_MAX } from "./limits.ts";
import { normaliseVisitPath, OTHER_PATH } from "./path.ts";

/*
 * data-model.md §10.9.4 and api.md §27. Negative first: a review token, a booking ref, a query
 * string or an over-long path must never be the value that leaves the browser or the route.
 */

test("dynamic page families collapse to one path", () => {
  assert.equal(normaliseVisitPath("/bookings/EB-7K3Q9P"), "/bookings");
  assert.equal(normaliseVisitPath("/bookings/EB-7K3Q9P/extra"), "/bookings");
  assert.equal(normaliseVisitPath("/bookings"), "/bookings");
  assert.equal(normaliseVisitPath("/reviews"), "/reviews");
});

test("a review token never survives normalisation", () => {
  const token = "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8S9t0UvW";
  const normalised = normaliseVisitPath(`/reviews/${token}`);
  assert.equal(normalised, "/reviews");
  assert.equal(normalised.includes(token), false);
  assert.equal(normaliseVisitPath(`/REVIEWS/${token}?stand=1#top`), "/reviews");
});

test("queries, fragments, case and trailing slashes are removed", () => {
  assert.equal(normaliseVisitPath("/"), "/");
  assert.equal(normaliseVisitPath(""), "/");
  assert.equal(normaliseVisitPath("?utm_source=x"), "/");
  assert.equal(normaliseVisitPath("/About/"), "/about");
  assert.equal(normaliseVisitPath("/homes/Osu-Garden-Flat?utm=x"), "/homes/osu-garden-flat");
  assert.equal(normaliseVisitPath("/homes/osu-garden-flat/book"), "/homes/osu-garden-flat/book");
});

test("a path longer than the API field becomes /other", () => {
  assert.equal(normaliseVisitPath(`/homes/${"a".repeat(VISIT_PATH_MAX)}`), OTHER_PATH);
  assert.equal(normaliseVisitPath(`/${"a".repeat(VISIT_PATH_MAX - 1)}`).length, VISIT_PATH_MAX);
});
