import type { BarChartRow, BarChartSeries } from "@superhost/ui";
import { addAnalyticsAmounts, formatAnalyticsAmount } from "@superhost/validation";

import { formatAnalyticsDay, formatPercent } from "./format.ts";
import type { FinanceCurrencyTotals, FinanceDay } from "./types.ts";

/*
 * The Finance tab's copy and per-currency helpers (design-tokens.md §8.8, api.md §34, FN-02). Plain
 * data and pure functions so `finance.test.ts` can read them with node --test. Money is never added
 * across currencies: every helper takes one currency, and the sums go through addAnalyticsAmounts.
 */

export const FINANCE_CARD_NOTE =
  "Amounts are shown per currency. Currencies are never added together.";

export const FINANCE_EMPTY = "No payments or costs in this period.";

export const FINANCE_FORBIDDEN = "Finance is for owners, admins and managers.";

export type FinanceTileKey =
  | "collected"
  | "refunds"
  | "netRevenue"
  | "runningCosts"
  | "netAfterCosts"
  | "losses"
  | "cancelledAfterPayment"
  | "missed"
  | "outstanding"
  | "averageBooking"
  | "successRate";

export const FINANCE_TILES: readonly { key: FinanceTileKey; label: string; sub: string }[] = [
  { key: "collected", label: "Collected", sub: "Paid by guests in this period." },
  { key: "refunds", label: "Refunds", sub: "Processed by Paystack in this period." },
  { key: "netRevenue", label: "Net revenue", sub: "Collected minus refunds." },
  {
    key: "runningCosts",
    label: "Running costs",
    sub: "Running costs are the bills and repairs recorded under Maintenance & bills.",
  },
  { key: "netAfterCosts", label: "Net after costs", sub: "Net revenue minus running costs." },
  { key: "losses", label: "Losses", sub: "Refunds processed in this period." },
  {
    key: "cancelledAfterPayment",
    label: "Cancelled after payment",
    sub: "Stays cancelled after payment: what was paid, and how much was kept. Already counted in Collected.",
  },
  {
    key: "missed",
    label: "Missed",
    sub: "Payments that failed or were abandoned and never completed.",
  },
  {
    key: "outstanding",
    label: "Outstanding",
    sub: "Confirmed stays still waiting for payment, as of today.",
  },
  {
    key: "averageBooking",
    label: "Average booking",
    sub: "Collected divided by successful payments.",
  },
  {
    key: "successRate",
    label: "Success rate",
    sub: "Successful payments out of all finished attempts.",
  },
];

export const FINANCE_SERIES = [
  { name: "Money in", tone: "ink" },
  { name: "Money out", tone: "terracotta" },
] as const satisfies readonly [BarChartSeries, BarChartSeries];

export function financeTileValues(totals: FinanceCurrencyTotals): Record<FinanceTileKey, string> {
  const money = (amountMinor: number) => formatAnalyticsAmount(amountMinor, totals.currency);
  return {
    collected: money(totals.collectedMinor),
    refunds: money(totals.refundedMinor),
    netRevenue: money(totals.netRevenueMinor),
    runningCosts: money(totals.expensesMinor),
    netAfterCosts: money(totals.netAfterCostsMinor),
    losses: money(totals.lossesMinor.refunds),
    cancelledAfterPayment: money(totals.cancelledAfterPayment.paidMinor),
    missed: money(totals.missedMinor),
    outstanding: money(totals.outstandingMinor),
    averageBooking: totals.averageBookingMinor === null ? "—" : money(totals.averageBookingMinor),
    successRate:
      totals.payments.successRatePercent === null
        ? "—"
        : formatPercent(totals.payments.successRatePercent),
  };
}

export function financeDailyRows(daily: readonly FinanceDay[], currency: string): BarChartRow[] {
  return daily
    .filter((day) => day.currency === currency)
    .map((day) => ({
      label: formatAnalyticsDay(day.date),
      values: [
        day.collectedMinor,
        addAnalyticsAmounts([
          { currency, amountMinor: day.refundedMinor },
          { currency, amountMinor: day.expensesMinor },
        ]).amountMinor,
      ],
    }));
}

export function financeRowsFor<T extends { currency: string }>(
  rows: readonly T[],
  currency: string,
): T[] {
  return rows.filter((row) => row.currency === currency);
}
