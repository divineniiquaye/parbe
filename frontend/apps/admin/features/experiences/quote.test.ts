import assert from "node:assert/strict";
import { test } from "node:test";

import {
  NOT_CONFIRMED_MESSAGE,
  PAYMENT_STARTED_MESSAGE,
  paymentStartedFromStatus,
  quoteFormSchema,
  quoteGate,
  quoteInputSchema,
  toQuotePayload,
} from "./quote.ts";

test("a quote is a positive decimal typed in the add-on's currency", () => {
  for (const price of ["450", "450.5", "450.50", "0.01"]) {
    assert.equal(quoteFormSchema.safeParse({ price }).success, true, price);
  }
  for (const price of ["", "0", "0.00", "-1", "450.123", "abc"]) {
    assert.equal(quoteFormSchema.safeParse({ price }).success, false, price);
  }
});

test("the quote body carries minor units", () => {
  assert.deepEqual(toQuotePayload({ price: "450.50" }), { priceMinor: 45050 });
  assert.deepEqual(toQuotePayload({ price: "450" }), { priceMinor: 45000 });
  assert.equal(toQuotePayload({ price: "0" }), null);
});

test("the API takes exactly one of priceMinor or decline: true", () => {
  assert.equal(quoteInputSchema.safeParse({ priceMinor: 45000 }).success, true);
  assert.equal(quoteInputSchema.safeParse({ decline: true }).success, true);
  assert.equal(quoteInputSchema.safeParse({}).success, false);
  assert.equal(quoteInputSchema.safeParse({ priceMinor: 45000, decline: true }).success, false);
  assert.equal(quoteInputSchema.safeParse({ priceMinor: 0 }).success, false);
  assert.equal(quoteInputSchema.safeParse({ priceMinor: -45000 }).success, false);
  assert.equal(quoteInputSchema.safeParse({ priceMinor: 450.5 }).success, false);
  assert.equal(quoteInputSchema.safeParse({ decline: false }).success, false);
  assert.equal(quoteInputSchema.safeParse({ priceMinor: 45000, note: "extra" }).success, false);
});

test("payment is started once the reservation is no longer awaiting payment", () => {
  assert.equal(paymentStartedFromStatus("paid"), true);
  assert.equal(paymentStartedFromStatus("refunded"), true);
  assert.equal(paymentStartedFromStatus("pending"), true);
  assert.equal(paymentStartedFromStatus("awaiting_payment"), false);
  assert.equal(paymentStartedFromStatus("not_required"), false);
});

test("a manager may quote a confirmed stay with no payment started", () => {
  assert.deepEqual(quoteGate("manager", "confirmed", false), {
    showControls: true,
    disabled: false,
    reason: null,
  });
  assert.deepEqual(quoteGate("owner", "confirmed", false), {
    showControls: true,
    disabled: false,
    reason: null,
  });
});

test("support never sees quote controls, even on a confirmed stay", () => {
  for (const role of ["support", "cleaner", "maintenance"] as const) {
    const gate = quoteGate(role, "confirmed", false);
    assert.equal(gate.showControls, false);
    assert.equal(gate.disabled, true);
  }
});

test("payment started disables the controls with the reason", () => {
  assert.deepEqual(quoteGate("admin", "confirmed", true), {
    showControls: true,
    disabled: true,
    reason: PAYMENT_STARTED_MESSAGE,
  });
});

test("a stay that is not confirmed disables the controls with the reason", () => {
  for (const status of ["tentative", "checked_in", "checked_out", "cancelled"] as const) {
    assert.deepEqual(quoteGate("manager", status, false), {
      showControls: true,
      disabled: true,
      reason: NOT_CONFIRMED_MESSAGE,
    });
  }
});
