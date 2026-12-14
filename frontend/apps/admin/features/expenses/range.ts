import type { DateRangePreset } from "@superhost/ui";
import {
  type AnalyticsPreset,
  analyticsPresetRange,
  type AnalyticsRange,
  type ExpenseCategory,
  type ExpenseGroup,
  expenseGroupValues,
  isExpenseCategory,
  parseAnalyticsRange,
} from "@superhost/validation";

/*
 * The Bills & repairs view in the URL (`?tab=bills`, api.md §33). The window is half-open like the
 * finance report (`from` inclusive, `to` exclusive, at most 400 days, api.md §33 "as §28"), so the
 * presets and the limits are the analytics ones. A missing window shows the last 30 days.
 */

export interface ExpenseView {
  range: AnalyticsRange;
  problem: string | null;
  propertyId: string;
  group: ExpenseGroup | "";
  category: ExpenseCategory | "";
}

export const EXPENSE_PRESETS: readonly { preset: AnalyticsPreset; label: string }[] = [
  { preset: "last7", label: "Last 7 days" },
  { preset: "last30", label: "Last 30 days" },
  { preset: "last90", label: "Last 90 days" },
  { preset: "thisYear", label: "This year" },
];

export const EXPENSE_MAX_DAYS = 400;

type Search = Record<string, string | string[] | undefined>;

function first(value: string | string[] | undefined): string {
  return (Array.isArray(value) ? value[0] : value) ?? "";
}

export function parseExpenseView(
  raw: Search,
  today: string,
  propertyIds: readonly string[],
): ExpenseView {
  const { range, problem } = parseAnalyticsRange({ from: raw.from, to: raw.to }, today);
  const propertyId = first(raw.propertyId);
  const group = first(raw.group);
  const category = first(raw.category);
  return {
    range,
    problem,
    propertyId: propertyIds.includes(propertyId) ? propertyId : "",
    group: (expenseGroupValues as readonly string[]).includes(group) ? (group as ExpenseGroup) : "",
    category: isExpenseCategory(category) ? category : "",
  };
}

export function expenseHref(view: Omit<ExpenseView, "problem">, cursor?: string): string {
  const query = new URLSearchParams({ tab: "bills", from: view.range.from, to: view.range.to });
  if (view.propertyId) query.set("propertyId", view.propertyId);
  if (view.group) query.set("group", view.group);
  if (view.category) query.set("category", view.category);
  if (cursor) query.set("cursor", cursor);
  return `/maintenance?${query.toString()}`;
}

export function expensePresetOptions(today: string): DateRangePreset[] {
  return EXPENSE_PRESETS.map(({ label, preset }) => ({
    label,
    value: analyticsPresetRange(preset, today),
  }));
}
