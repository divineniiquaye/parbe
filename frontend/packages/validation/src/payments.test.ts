import assert from "node:assert/strict";
import { test } from "node:test";

import { paymentAttempt, refund, reservationPayments } from "./payments.ts";

/*
 * design-tokens.md §8.8, api.md §29: the read-only payments view. Negative cases first — an amount
 * that is not a whole number of minor units, a negative amount and a status the API does not send
 * are all refused before a screen could print them.
 */

const ID = "6f1c7e2a-3b4d-4c5e-8f90-123456789abc";

function refundRow(overrides: Record<string, unknown> = {}) {
  return {
    id: ID,
    amountMinor: 120000,
    currency: "GHS",
    status: "processed",
    createdAt: "2026-11-27T09:00:00Z",
    processedAt: "2026-11-28T10:30:00Z",
    ...overrides,
  };
}

function attemptRow(overrides: Record<string, unknown> = {}) {
  return {
    reference: "PAY-8f2c1a",
    amountMinor: 285000,
    currency: "GHS",
    mode: "live",
    status: "paid",
    createdAt: "2026-11-26T08:00:00Z",
    paidAt: "2026-11-26T08:02:00Z",
    ...overrides,
  };
}

test("a refund with an unknown status is refused", () => {
  for (const status of ["reversed", "settled", "paid", "", "PROCESSED"]) {
    assert.equal(refund.safeParse(refundRow({ status })).success, false, status);
  }
  for (const status of ["pending", "processed", "failed"]) {
    assert.equal(refund.safeParse(refundRow({ status })).success, true, status);
  }
});

test("a refund amount that is not a whole non-negative number of minor units is refused", () => {
  for (const amountMinor of [12.5, -1, 0.1, "120000", null]) {
    assert.equal(refund.safeParse(refundRow({ amountMinor })).success, false, String(amountMinor));
  }
  assert.equal(refund.safeParse(refundRow({ amountMinor: 0 })).success, true);
});

test("a refund with a missing or extra field is refused", () => {
  const { processedAt: _omit, ...noProcessedAt } = refundRow();
  assert.equal(refund.safeParse(noProcessedAt).success, false);
  assert.equal(refund.safeParse(refundRow({ processedAt: null })).success, true);
  assert.equal(refund.safeParse(refundRow({ refundedBy: "someone" })).success, false);
  assert.equal(refund.safeParse(refundRow({ id: "not-a-uuid" })).success, false);
  assert.equal(refund.safeParse(refundRow({ currency: "ghs" })).success, false);
});

test("a payment attempt with an unknown status is refused", () => {
  for (const status of ["processing", "successful", "refunded", "PENDING"]) {
    assert.equal(paymentAttempt.safeParse(attemptRow({ status })).success, false, status);
  }
  for (const status of ["initialized", "paid", "failed", "abandoned"]) {
    assert.equal(paymentAttempt.safeParse(attemptRow({ status })).success, true, status);
  }
});

test("a payment attempt with an unknown mode or a non-integer amount is refused", () => {
  assert.equal(paymentAttempt.safeParse(attemptRow({ mode: "sandbox" })).success, false);
  assert.equal(paymentAttempt.safeParse(attemptRow({ mode: "test" })).success, true);
  assert.equal(paymentAttempt.safeParse(attemptRow({ amountMinor: 2850.5 })).success, false);
  assert.equal(paymentAttempt.safeParse(attemptRow({ amountMinor: -2850 })).success, false);
  assert.equal(paymentAttempt.safeParse(attemptRow({ reference: "" })).success, false);
});

test("the reservation payments response keeps its totals and both lists", () => {
  const body = {
    attempts: [attemptRow()],
    refunds: [refundRow()],
    paidMinor: 285000,
    refundedMinor: 120000,
    currency: "GHS",
  };
  assert.equal(reservationPayments.safeParse(body).success, true);
  assert.equal(reservationPayments.safeParse({ ...body, paidMinor: null }).success, true);
  assert.equal(reservationPayments.safeParse({ ...body, currency: null }).success, true);
  assert.equal(reservationPayments.safeParse({ ...body, refundedMinor: -1 }).success, false);
  assert.equal(reservationPayments.safeParse({ ...body, attempts: {} }).success, false);
  assert.equal(reservationPayments.safeParse({ ...body, refund: "none" }).success, false);
});
