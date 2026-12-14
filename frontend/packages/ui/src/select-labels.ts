import type { ReactNode } from "react";

export type SelectLabels = Record<string, ReactNode>;

export function labelMap(items: unknown): SelectLabels | undefined {
  if (items === null || items === undefined || typeof items !== "object") return undefined;
  if (!Array.isArray(items)) return items as SelectLabels;
  const labels: SelectLabels = {};
  const visit = (entries: readonly unknown[]) => {
    for (const entry of entries) {
      if (entry === null || typeof entry !== "object") continue;
      if ("items" in entry && Array.isArray(entry.items)) {
        visit(entry.items);
      } else if ("value" in entry && "label" in entry) {
        labels[String(entry.value)] = entry.label as ReactNode;
      }
    }
  };
  visit(items);
  return labels;
}

export function valueText(value: unknown, labels: SelectLabels | undefined): string {
  const key = typeof value === "string" || typeof value === "number" ? String(value) : undefined;
  if (key === undefined) return "";
  const label = labels?.[key];
  return typeof label === "string" || typeof label === "number" ? String(label) : key;
}

export function summarizeValues(
  values: readonly unknown[],
  labels: SelectLabels | undefined,
): string | null {
  if (values.length === 0) return null;
  if (values.length > 2) return `${values.length} selected`;
  return values.map((value) => valueText(value, labels)).join(", ");
}
