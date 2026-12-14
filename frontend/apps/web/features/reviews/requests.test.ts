import assert from "node:assert/strict";
import { test } from "node:test";

import type { ReviewSubmitValues } from "@superhost/validation";

import {
  REVIEW_LOOKUP_PATH,
  REVIEW_SUBMIT_PATH,
  reviewLookupRequest,
  reviewSubmitRequest,
} from "./requests.ts";

/*
 * api.md §25.2, AGENTS.md §7: the token travels only in a POST body. The paths are constants, so a
 * token can never reach the API's request log through a path, and neither call sets a query.
 */

const token = "a".repeat(43);

test("the lookup sends the token in the POST body and nowhere else", () => {
  const request = reviewLookupRequest(token);
  assert.equal(request.path, "/v1/public/reviews/lookup");
  assert.equal(request.path, REVIEW_LOOKUP_PATH);
  assert.equal(request.method, "POST");
  assert.equal(request.path.includes(token), false);
  assert.equal("query" in request, false);
  assert.deepEqual(request.body, { token });
});

test("the submit sends the token only inside its validated body", () => {
  const values: ReviewSubmitValues = {
    token,
    overall: 5,
    ratings: { cleanliness: 5, accuracy: 4, communication: 5, location: 4, value: 5 },
    comment: "Quiet and clean.",
    displayName: "Ama",
  };
  const request = reviewSubmitRequest(values);
  assert.equal(request.path, REVIEW_SUBMIT_PATH);
  assert.equal(request.method, "POST");
  assert.equal(request.path.includes(token), false);
  assert.equal("query" in request, false);
  assert.deepEqual(request.body, values);

  const serialised = JSON.stringify(request);
  const occurrences = serialised.split(token).length - 1;
  assert.equal(occurrences, 1);
});

test("the request builders never put a token in the path for any token", () => {
  for (const value of ["b".repeat(43), "_-_-_".padEnd(43, "a")]) {
    assert.equal(reviewLookupRequest(value).path, REVIEW_LOOKUP_PATH);
    assert.equal(
      reviewSubmitRequest({
        token: value,
        overall: 1,
        ratings: { cleanliness: 1, accuracy: 1, communication: 1, location: 1, value: 1 },
        comment: "",
        displayName: "Ama",
      }).path,
      REVIEW_SUBMIT_PATH,
    );
  }
});
