import assert from "node:assert/strict";
import { test } from "node:test";

import {
  publicReviewQuery,
  reviewHideInput,
  reviewLookupInput,
  reviewRequestInput,
  reviewSubmitInput,
  type ReviewSubmitValues,
  staffReviewQuery,
} from "./reviews.ts";

/*
 * design-tokens.md §8.7, api.md §25.2 and data-model.md §10.4: the review link's limits, negative
 * cases first. The API rejects these too; the website must not send them.
 */

const token = "a".repeat(43);
const ratings = { cleanliness: 5, accuracy: 4, communication: 5, location: 4, value: 5 };

function valid(overrides: Partial<Record<string, unknown>> = {}) {
  return {
    token,
    overall: 5,
    ratings,
    comment: "Quiet, clean and close to everything.",
    displayName: "Ama",
    ...overrides,
  };
}

test("a rating of 0 or 6 is refused for the overall score and every category", () => {
  for (const score of [0, 6, -1, 4.5]) {
    assert.equal(
      reviewSubmitInput.safeParse(valid({ overall: score })).success,
      false,
      `overall ${score}`,
    );
    for (const key of Object.keys(ratings)) {
      assert.equal(
        reviewSubmitInput.safeParse(valid({ ratings: { ...ratings, [key]: score } })).success,
        false,
        `${key} ${score}`,
      );
    }
  }
});

test("a display name with an @, a link or more than 40 characters is refused", () => {
  for (const displayName of ["ama@example.com", "https://example.com", "x".repeat(41)]) {
    assert.equal(reviewSubmitInput.safeParse(valid({ displayName })).success, false, displayName);
  }
  assert.equal(reviewSubmitInput.safeParse(valid({ displayName: "x".repeat(40) })).success, true);
  assert.equal(
    reviewSubmitInput.safeParse(valid({ displayName: " Ama " })).data?.displayName,
    "Ama",
  );
  assert.equal(reviewSubmitInput.safeParse(valid({ displayName: "   " })).success, false);
});

test("a comment longer than 2000 characters is refused and an empty comment is allowed", () => {
  assert.equal(reviewSubmitInput.safeParse(valid({ comment: "x".repeat(2001) })).success, false);
  assert.equal(reviewSubmitInput.safeParse(valid({ comment: "x".repeat(2000) })).success, true);
  assert.equal(reviewSubmitInput.safeParse(valid({ comment: "" })).success, true);
  assert.equal(reviewSubmitInput.safeParse(valid({ comment: undefined })).success, true);
  assert.equal(
    reviewSubmitInput.safeParse(valid({ comment: undefined })).data?.comment,
    "",
    "an absent comment becomes the contract's empty string",
  );
});

test("a token is exactly 43 base64url characters, in both lookup and submit", () => {
  for (const bad of ["a".repeat(42), "a".repeat(44), `${"a".repeat(42)}=`, "a".repeat(42) + "+"]) {
    assert.equal(reviewLookupInput.safeParse({ token: bad }).success, false, bad);
    assert.equal(reviewSubmitInput.safeParse(valid({ token: bad })).success, false, bad);
  }
  assert.equal(reviewLookupInput.safeParse({ token }).success, true);
  assert.equal(reviewSubmitInput.safeParse(valid()).success, true);
});

test("the submit body rejects unknown fields and is a plain serialisable object", () => {
  assert.equal(reviewSubmitInput.safeParse(valid({ admin: true })).success, false);
  assert.equal(
    reviewSubmitInput.safeParse(valid({ ratings: { ...ratings, admin: 5 } })).success,
    false,
  );
  const parsed = reviewSubmitInput.safeParse(valid());
  assert.equal(parsed.success, true);
  const body: ReviewSubmitValues = parsed.data!;
  assert.deepEqual(JSON.parse(JSON.stringify(body)), body);
});

test("the public review list takes a cursor and a limit of 1 to 20 only", () => {
  assert.equal(publicReviewQuery.safeParse({}).success, true);
  assert.equal(publicReviewQuery.safeParse({ limit: 1 }).success, true);
  assert.equal(publicReviewQuery.safeParse({ limit: 20 }).success, true);
  assert.equal(publicReviewQuery.safeParse({ limit: 0 }).success, false);
  assert.equal(publicReviewQuery.safeParse({ limit: 21 }).success, false);
  assert.equal(publicReviewQuery.safeParse({ cursor: "abc_-123" }).success, true);
  assert.equal(publicReviewQuery.safeParse({ cursor: "abc=" }).success, false);
  assert.equal(publicReviewQuery.safeParse({ propertySlug: "osu" }).success, false);
});

/*
 * The staff surface (api.md §25.1, data-model.md §10.4 rule 8). Negative cases first: the hide
 * reason is checked in the dialog and again in the server action with the same schema.
 */

test("a hide reason shorter than 3 characters is refused, before and after trimming", () => {
  for (const reason of ["", "no", "  a  ", "   ", "\n\t"]) {
    assert.equal(reviewHideInput.safeParse({ reason }).success, false, JSON.stringify(reason));
  }
  assert.equal(reviewHideInput.safeParse({ reason: "abc" }).success, true);
});

test("a hide reason longer than 500 characters is refused and 500 is allowed", () => {
  assert.equal(reviewHideInput.safeParse({ reason: "x".repeat(501) }).success, false);
  assert.equal(reviewHideInput.safeParse({ reason: "x".repeat(500) }).success, true);
  assert.equal(reviewHideInput.safeParse({ reason: "x".repeat(5000) }).success, false);
});

test("a hide reason is trimmed and the body refuses unknown fields", () => {
  assert.equal(reviewHideInput.safeParse({ reason: "  Off topic  " }).data?.reason, "Off topic");
  assert.equal(reviewHideInput.safeParse({ reason: "Off topic", hiddenBy: "me" }).success, false);
  assert.equal(reviewHideInput.safeParse({}).success, false);
});

test("the staff review list refuses a rating outside 1..5 and a non-integer score", () => {
  for (const rating of [0, 6, -1, 4.5, "six"]) {
    assert.equal(staffReviewQuery.safeParse({ rating }).success, false, String(rating));
  }
  for (const rating of [1, 2, 3, 4, 5]) {
    assert.equal(staffReviewQuery.safeParse({ rating }).success, true, String(rating));
  }
});

test("the staff review list takes published, hidden or all, and a known property id", () => {
  assert.equal(staffReviewQuery.safeParse({ status: "all" }).success, true);
  assert.equal(staffReviewQuery.safeParse({ status: "published" }).success, true);
  assert.equal(staffReviewQuery.safeParse({ status: "hidden" }).success, true);
  assert.equal(staffReviewQuery.safeParse({ status: "draft" }).success, false);
  assert.equal(
    staffReviewQuery.safeParse({ propertyId: "6f1c7e2a-3b4d-4c5e-8f90-123456789abc" }).success,
    true,
  );
  assert.equal(staffReviewQuery.safeParse({ propertyId: "osu-garden-flat" }).success, false);
  assert.equal(staffReviewQuery.safeParse({ propertyId: "" }).success, false);
});

test("the staff review list clamps a limit to 1..100 and takes an opaque cursor only", () => {
  assert.equal(staffReviewQuery.safeParse({}).success, true);
  assert.equal(staffReviewQuery.safeParse({ limit: 1 }).success, true);
  assert.equal(staffReviewQuery.safeParse({ limit: 100 }).success, true);
  assert.equal(staffReviewQuery.safeParse({ limit: 0 }).success, false);
  assert.equal(staffReviewQuery.safeParse({ limit: 101 }).success, false);
  assert.equal(staffReviewQuery.safeParse({ limit: 2.5 }).success, false);
  assert.equal(staffReviewQuery.safeParse({ cursor: "abc_-123" }).success, true);
  assert.equal(staffReviewQuery.safeParse({ cursor: "abc=" }).success, false);
  assert.equal(staffReviewQuery.safeParse({ sort: "oldest" }).success, false);
});

test("a review request refuses an empty channel list and a channel the API does not know", () => {
  assert.equal(reviewRequestInput.safeParse({ channels: [] }).success, false);
  assert.equal(reviewRequestInput.safeParse({ channels: ["email", "sms"] }).success, true);
  assert.equal(reviewRequestInput.safeParse({ channels: ["email"] }).success, true);
  assert.equal(reviewRequestInput.safeParse({ channels: ["whatsapp"] }).success, false);
  assert.equal(reviewRequestInput.safeParse({}).success, true);
  assert.equal(reviewRequestInput.safeParse({ channels: ["email"], token: "x" }).success, false);
});
