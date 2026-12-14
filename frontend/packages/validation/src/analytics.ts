import { z } from "zod";

/*
 * Analytics range and money rules (api.md §28, design-tokens.md §8.8). The admin parses the range
 * from the URL with the same rules the API applies — a half-open window of 1..400 days — so a bad
 * range never reaches the API. Money is formatted per currency and never added across currencies.
 */

export const ANALYTICS_MAX_DAYS = 400;

export const ANALYTICS_DEFAULT_DAYS = 30;

export const ANALYTICS_RANGE_FALLBACK = "That date range is not valid. The last 30 days are shown.";

const DAY_MS = 24 * 60 * 60 * 1000;
const DAY_PATTERN = /^\d{4}-\d{2}-\d{2}$/;

export interface AnalyticsRange {
  from: string;
  to: string;
}

export interface AnalyticsAmount {
  currency: string;
  amountMinor: number;
}

export function isAnalyticsDay(value: string): boolean {
  if (!DAY_PATTERN.test(value)) return false;
  const [year = -1, month = -1, day = -1] = value.split("-").map(Number);
  const date = new Date(Date.UTC(year, month - 1, day));
  return (
    date.getUTCFullYear() === year && date.getUTCMonth() === month - 1 && date.getUTCDate() === day
  );
}

function dayMs(value: string): number {
  const [year = 1970, month = 1, day = 1] = value.split("-").map(Number);
  return Date.UTC(year, month - 1, day);
}

export function addAnalyticsDays(day: string, days: number): string {
  return new Date(dayMs(day) + days * DAY_MS).toISOString().slice(0, 10);
}

export function analyticsRangeDays(range: AnalyticsRange): number {
  return Math.round((dayMs(range.to) - dayMs(range.from)) / DAY_MS);
}

const dayField = z
  .string()
  .regex(DAY_PATTERN, "Use dates like 2026-12-02.")
  .refine(isAnalyticsDay, "Use a real calendar date.");

export const analyticsRangeInput = z
  .strictObject({ from: dayField, to: dayField })
  .superRefine((range, ctx) => {
    const days = analyticsRangeDays(range);
    if (days < 1) {
      ctx.addIssue({
        code: "custom",
        path: ["to"],
        message: "The end date must be after the start date.",
      });
    } else if (days > ANALYTICS_MAX_DAYS) {
      ctx.addIssue({
        code: "custom",
        path: ["to"],
        message: `Choose at most ${ANALYTICS_MAX_DAYS} days.`,
      });
    }
  });
export type AnalyticsRangeValues = z.infer<typeof analyticsRangeInput>;

export const analyticsPresetValues = ["last7", "last30", "last90", "thisYear"] as const;
export type AnalyticsPreset = (typeof analyticsPresetValues)[number];

export function analyticsLastDays(today: string, days: number): AnalyticsRange {
  return { from: addAnalyticsDays(today, -(days - 1)), to: addAnalyticsDays(today, 1) };
}

export function analyticsDefaultRange(today: string): AnalyticsRange {
  return analyticsLastDays(today, ANALYTICS_DEFAULT_DAYS);
}

export function analyticsPresetRange(preset: AnalyticsPreset, today: string): AnalyticsRange {
  switch (preset) {
    case "last7":
      return analyticsLastDays(today, 7);
    case "last30":
      return analyticsDefaultRange(today);
    case "last90":
      return analyticsLastDays(today, 90);
    case "thisYear":
      return { from: `${today.slice(0, 4)}-01-01`, to: addAnalyticsDays(today, 1) };
  }
}

function first(value: string | string[] | undefined): string {
  return (Array.isArray(value) ? value[0] : value) ?? "";
}

export interface ParsedAnalyticsRange {
  range: AnalyticsRange;
  problem: string | null;
}

export function parseAnalyticsRange(
  raw: { from?: string | string[] | undefined; to?: string | string[] | undefined },
  today: string,
): ParsedAnalyticsRange {
  const from = first(raw.from);
  const to = first(raw.to);
  if (from === "" && to === "") return { range: analyticsDefaultRange(today), problem: null };

  const parsed = analyticsRangeInput.safeParse({ from, to });
  if (parsed.success) return { range: parsed.data, problem: null };
  return { range: analyticsDefaultRange(today), problem: ANALYTICS_RANGE_FALLBACK };
}

export function analyticsCurrencyTotals(amounts: readonly AnalyticsAmount[]): AnalyticsAmount[] {
  const totals = new Map<string, number>();
  for (const { currency, amountMinor } of amounts) {
    totals.set(currency, (totals.get(currency) ?? 0) + amountMinor);
  }
  return [...totals].map(([currency, amountMinor]) => ({ currency, amountMinor }));
}

export function addAnalyticsAmounts(amounts: readonly AnalyticsAmount[]): AnalyticsAmount {
  const head = amounts[0];
  if (!head) throw new RangeError("No amounts to add.");
  let total = 0;
  for (const { currency, amountMinor } of amounts) {
    if (currency !== head.currency) {
      throw new RangeError(`Amounts of ${head.currency} and ${currency} are never added.`);
    }
    total += amountMinor;
  }
  return { currency: head.currency, amountMinor: total };
}

export function formatAnalyticsAmount(amountMinor: number, currency: string): string {
  try {
    const digits =
      new Intl.NumberFormat("en-US", { style: "currency", currency }).resolvedOptions()
        .maximumFractionDigits ?? 2;
    return new Intl.NumberFormat("en-US", {
      style: "currency",
      currency,
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    }).format(amountMinor / 10 ** digits);
  } catch {
    return `${(amountMinor / 100).toFixed(2)} ${currency}`;
  }
}

export function formatAnalyticsAmounts(amounts: readonly AnalyticsAmount[]): string {
  return analyticsCurrencyTotals(amounts)
    .map(({ amountMinor, currency }) => formatAnalyticsAmount(amountMinor, currency))
    .join(" · ");
}
