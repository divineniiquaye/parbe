import assert from "node:assert/strict";
import { test } from "node:test";

import type { Quote } from "@superhost/validation";

import { hasNoFeeLines, QUOTE_LINE_KINDS } from "./quote-fees.ts";

/*
 * The homepage says "No service fee on top" (design-tokens.md §6.1). That sentence is a claim
 * about the API, not marketing: api.md §15 defines the quote with one line kind, `nights`, and the
 * total as the sum of its lines. If a fee line ever appears, these tests fail and the copy must go.
 */

const CONTRACT_QUOTE: Quote = {
  available: true,
  checkIn: "2026-12-10",
  checkOut: "2026-12-13",
  nights: 3,
  guests: 2,
  nightlyPriceMinor: 95000,
  currency: "GHS",
  lineItems: [{ kind: "nights", label: "3 nights × GHS 950.00", amountMinor: 285000 }],
  totalMinor: 285000,
  payment: { required: false, provider: null },
  problems: [],
};

test("the contract quote has nights only, so the no-fees claim is true", () => {
  assert.deepEqual(QUOTE_LINE_KINDS, ["nights"]);
  assert.equal(hasNoFeeLines(CONTRACT_QUOTE), true);
  assert.equal(
    CONTRACT_QUOTE.lineItems.reduce((total, item) => total + item.amountMinor, 0),
    CONTRACT_QUOTE.totalMinor,
    "the total is the nights and nothing hidden in it",
  );
});

test("a fee line of any kind makes the claim false", () => {
  const withServiceFee = {
    lineItems: [
      ...CONTRACT_QUOTE.lineItems,
      { kind: "service_fee" as never, label: "Service fee", amountMinor: 12000 },
    ],
  };
  assert.equal(hasNoFeeLines(withServiceFee), false);

  const withCleaningFee = {
    lineItems: [{ kind: "cleaning" as never, label: "Cleaning", amountMinor: 5000 }],
  };
  assert.equal(hasNoFeeLines(withCleaningFee), false);
});

test("an empty quote carries no fee lines either", () => {
  assert.equal(hasNoFeeLines({ lineItems: [] }), true);
});
