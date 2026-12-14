import type { PropertyKind } from "@superhost/validation";

import type { AnalyticsDevice, RequestSource } from "./types";

/*
 * Display helpers for the analytics page (design-tokens.md §8.8). Counts are en-GB; percentages
 * arrive with one decimal from the API and keep it; country names come from Intl.DisplayNames.
 */

const COUNT = new Intl.NumberFormat("en-GB");
const ONE_DECIMAL = new Intl.NumberFormat("en-GB", {
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
});

const REGION_NAMES = (() => {
  try {
    return new Intl.DisplayNames(["en"], { type: "region" });
  } catch {
    return null;
  }
})();

const DEVICE_LABELS: Record<AnalyticsDevice, string> = {
  mobile: "Mobile",
  tablet: "Tablet",
  desktop: "Desktop",
};

const KIND_LABELS: Record<PropertyKind, string> = {
  apartment: "Apartment",
  space: "Space",
};

const SOURCE_LABELS: Record<RequestSource, string> = {
  website: "Website",
  manual: "Manual",
  ical: "iCal",
};

export function formatCount(value: number): string {
  return COUNT.format(value);
}

export function formatPercent(value: number): string {
  return `${ONE_DECIMAL.format(value)}%`;
}

export function formatPagesPerVisitor(pageViews: number, visitors: number): string {
  if (visitors <= 0) return "—";
  return ONE_DECIMAL.format(pageViews / visitors);
}

export function formatAnalyticsDay(day: string): string {
  const date = new Date(`${day}T00:00:00Z`);
  if (Number.isNaN(date.getTime())) return day;
  return date.toLocaleDateString("en-GB", {
    timeZone: "UTC",
    day: "numeric",
    month: "short",
    year: "numeric",
  });
}

export function countryName(code: string | null): string {
  if (code === null || code === "") return "Unknown";
  try {
    return REGION_NAMES?.of(code.toUpperCase()) ?? code;
  } catch {
    return code;
  }
}

export function deviceLabel(device: AnalyticsDevice): string {
  return DEVICE_LABELS[device];
}

export function kindLabel(kind: PropertyKind): string {
  return KIND_LABELS[kind];
}

export function sourceLabel(source: RequestSource): string {
  return SOURCE_LABELS[source];
}

export function countLabel(count: number, singular: string, plural: string): string {
  return `${formatCount(count)} ${count === 1 ? singular : plural}`;
}
