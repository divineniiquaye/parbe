import assert from "node:assert/strict";
import { test } from "node:test";

import {
  FINANCE_CARD_NOTE,
  FINANCE_EMPTY,
  FINANCE_FORBIDDEN,
  FINANCE_SERIES,
  FINANCE_TILES,
  financeDailyRows,
  financeRowsFor,
} from "./finance.ts";
import { formatAnalyticsDay } from "./format.ts";
import type { FinanceDay } from "./types.ts";

/*
 * Negative first (FN-02). Money is per currency and never summed across currencies: the Money in and
 * Money out chart, the tables and the tiles only ever hold one currency's amounts. The copy is
 * design-tokens.md §8.8, verbatim.
 */

test("the Finance copy is design-tokens.md §8.8, verbatim", () => {
  assert.equal(
    FINANCE_CARD_NOTE,
    "Amounts are shown per currency. Currencies are never added together.",
  );
  assert.equal(FINANCE_EMPTY, "No payments or costs in this period.");
  assert.equal(FINANCE_FORBIDDEN, "Finance is for owners, admins and managers.");
  assert.deepEqual(
    FINANCE_TILES.map(({ label, sub }) => [label, sub]),
    [
      ["Collected", "Paid by guests in this period."],
      ["Refunds", "Processed by Paystack in this period."],
      ["Net revenue", "Collected minus refunds."],
      [
        "Running costs",
        "Running costs are the bills and repairs recorded under Maintenance & bills.",
      ],
      ["Net after costs", "Net revenue minus running costs."],
      ["Losses", "Refunds processed in this period."],
      [
        "Cancelled after payment",
        "Stays cancelled after payment: what was paid, and how much was kept. Already counted in Collected.",
      ],
      ["Missed", "Payments that failed or were abandoned and never completed."],
      ["Outstanding", "Confirmed stays still waiting for payment, as of today."],
      ["Average booking", "Collected divided by successful payments."],
      ["Success rate", "Successful payments out of all finished attempts."],
    ],
  );
});

test("the chart's two series are Money in (ink) and Money out (terracotta)", () => {
  assert.deepEqual(
    FINANCE_SERIES.map(({ name, tone }) => [name, tone]),
    [
      ["Money in", "ink"],
      ["Money out", "terracotta"],
    ],
  );
});

const DAYS: FinanceDay[] = [
  {
    date: "2026-12-01",
    currency: "GHS",
    collectedMinor: 10_000,
    refundedMinor: 2_000,
    expensesMinor: 500,
  },
  {
    date: "2026-12-01",
    currency: "USD",
    collectedMinor: 7_000,
    refundedMinor: 0,
    expensesMinor: 900,
  },
  { date: "2026-12-02", currency: "GHS", collectedMinor: 0, refundedMinor: 0, expensesMinor: 0 },
];

test("the Money in and Money out rows hold one currency only, every day of its range", () => {
  const rows = financeDailyRows(DAYS, "GHS");
  assert.deepEqual(
    rows.map((row) => row.label),
    [formatAnalyticsDay("2026-12-01"), formatAnalyticsDay("2026-12-02")],
  );
  // Money in is collected; Money out is refunds plus running costs, both in GHS. The USD row never
  // reaches the GHS bars, and the USD day adds nothing to the GHS total.
  assert.deepEqual(
    rows.map((row) => Array.from(row.values)),
    [
      [10_000, 2_500],
      [0, 0],
    ],
  );
});

test("a USD row never adds to a GHS bar, and a currency with no rows has an empty chart", () => {
  assert.deepEqual(
    financeDailyRows(DAYS, "USD").map((row) => Array.from(row.values)),
    [[7_000, 900]],
  );
  assert.deepEqual(financeDailyRows(DAYS, "EUR"), []);
});

test("by-property and by-category rows are filtered to the currency, never mixed", () => {
  const rows = [
    { propertyId: "a", currency: "GHS", collectedMinor: 1 },
    { propertyId: "a", currency: "USD", collectedMinor: 2 },
    { propertyId: "b", currency: "GHS", collectedMinor: 3 },
  ];
  assert.deepEqual(
    financeRowsFor(rows, "GHS").map((row) => row.collectedMinor),
    [1, 3],
  );
  assert.deepEqual(financeRowsFor(rows, "USD"), [rows[1]]);
});
