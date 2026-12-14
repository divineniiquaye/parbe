import assert from "node:assert/strict";
import { test } from "node:test";

import {
  hasReviewFilters,
  nextReviewHref,
  parseReviewFilters,
  reviewFilterQuery,
} from "./filters.ts";

/*
 * Negative first (design-tokens.md §8.8, api.md §25.1): an invalid property id, a rating outside
 * 1..5 and a malformed cursor are dropped before the API sees them, and paging never loses the
 * filters.
 */

const PROPERTY_ID = "6f1c7e2a-3b4d-4c5e-8f90-123456789abc";

test("an unknown or malformed status is ignored", () => {
  assert.deepEqual(parseReviewFilters({ status: "published" }), { status: "published" });
  assert.deepEqual(parseReviewFilters({ status: "hidden" }), { status: "hidden" });
  assert.deepEqual(parseReviewFilters({ status: "all" }), {});
  assert.deepEqual(parseReviewFilters({ status: "draft" }), {});
});

test("a property id that is not a uuid is ignored", () => {
  assert.deepEqual(parseReviewFilters({ propertyId: PROPERTY_ID }), { propertyId: PROPERTY_ID });
  assert.deepEqual(parseReviewFilters({ propertyId: "osu-garden-flat" }), {});
  assert.deepEqual(parseReviewFilters({ propertyId: "" }), {});
});

test("a rating of 0, 6 or text is ignored; 1..5 is kept", () => {
  for (const rating of ["0", "6", "-1", "4.5", "five"]) {
    assert.deepEqual(parseReviewFilters({ rating }), {}, rating);
  }
  for (const rating of ["1", "2", "3", "4", "5"]) {
    assert.deepEqual(parseReviewFilters({ rating }), { rating: Number(rating) }, rating);
  }
});

test("a malformed cursor is ignored and a valid one is kept", () => {
  assert.deepEqual(parseReviewFilters({ cursor: "abc_-123" }), { cursor: "abc_-123" });
  assert.deepEqual(parseReviewFilters({ cursor: "abc=" }), {});
  assert.deepEqual(parseReviewFilters({ cursor: "x".repeat(513) }), {});
});

test("the first value of an array (Next's shape) is used", () => {
  assert.deepEqual(parseReviewFilters({ status: ["hidden", "published"] }), { status: "hidden" });
  assert.deepEqual(parseReviewFilters({ rating: ["9", "4"] }), {});
});

test("only the applied filters go in the query, never the cursor", () => {
  assert.equal(reviewFilterQuery({}), "");
  assert.equal(
    reviewFilterQuery({
      propertyId: PROPERTY_ID,
      status: "hidden",
      rating: 4,
      cursor: "abc",
    }),
    `propertyId=${PROPERTY_ID}&status=hidden&rating=4`,
  );
  assert.equal(hasReviewFilters({}), false);
  assert.equal(hasReviewFilters({ cursor: "abc" }), false, "paging is not a filter");
  assert.equal(hasReviewFilters({ rating: 5 }), true);
});

test("the next page keeps every filter and adds the cursor", () => {
  assert.equal(
    nextReviewHref({ status: "published", rating: 5 }, "abc_-123"),
    "/reviews?status=published&rating=5&cursor=abc_-123",
  );
  assert.equal(nextReviewHref({}, "abc"), "/reviews?cursor=abc");
});
