import type { DateRangePreset } from "@superhost/ui";
import {
  type AnalyticsPreset,
  analyticsPresetRange,
  type AnalyticsRange,
} from "@superhost/validation";

/*
 * The four tabs and the URL shapes of the analytics page (design-tokens.md §8.8). The route holds
 * the chosen tab and the half-open day range, so a reload, a link and the back button all show the
 * same report.
 */

export const ANALYTICS_TABS = ["traffic", "homes", "finance", "bookings"] as const;
export type AnalyticsTab = (typeof ANALYTICS_TABS)[number];

export const ANALYTICS_TAB_LABELS: Record<AnalyticsTab, string> = {
  traffic: "Traffic",
  homes: "Homes",
  finance: "Finance",
  bookings: "Bookings",
};

export const ANALYTICS_PRESETS: readonly { preset: AnalyticsPreset; label: string }[] = [
  { preset: "last7", label: "Last 7 days" },
  { preset: "last30", label: "Last 30 days" },
  { preset: "last90", label: "Last 90 days" },
  { preset: "thisYear", label: "This year" },
];

function first(value: string | string[] | undefined): string | undefined {
  return Array.isArray(value) ? value[0] : value;
}

export function parseAnalyticsTab(raw: string | string[] | undefined): AnalyticsTab {
  const value = first(raw);
  if (value === "payments") return "finance";
  return ANALYTICS_TABS.find((tab) => tab === value) ?? "traffic";
}

export function analyticsHref(tab: AnalyticsTab, range: AnalyticsRange | null): string {
  const query = new URLSearchParams({ tab });
  if (range) {
    query.set("from", range.from);
    query.set("to", range.to);
  }
  return `/analytics?${query.toString()}`;
}

export function legacyPaymentsHref(raw: {
  tab?: string | string[] | undefined;
  from?: string | string[] | undefined;
  to?: string | string[] | undefined;
}): string | null {
  if (first(raw.tab) !== "payments") return null;
  const query = new URLSearchParams({ tab: "finance" });
  const from = first(raw.from);
  const to = first(raw.to);
  if (from) query.set("from", from);
  if (to) query.set("to", to);
  return `/analytics?${query.toString()}`;
}

export function analyticsPresetOptions(today: string): DateRangePreset[] {
  return ANALYTICS_PRESETS.map(({ label, preset }) => ({
    label,
    value: analyticsPresetRange(preset, today),
  }));
}
