"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useCallback } from "react";

import { useSelectChange } from "@/lib/select-change";
import {
  DateRangePicker,
  type DateRangePreset,
  type DateRangeValue,
  Field,
  FieldLabel,
  Select,
  SelectContent,
  SelectGroup,
  SelectGroupLabel,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@superhost/ui";
import {
  type AnalyticsRange,
  EXPENSE_CATEGORY_LABEL,
  EXPENSE_GROUP_LABEL,
  expenseCategoriesIn,
  type ExpenseCategory,
  expenseCategoryValues,
  type ExpenseGroup,
  expenseGroupValues,
  isExpenseCategory,
} from "@superhost/validation";

import { EXPENSE_MAX_DAYS, expenseHref, type ExpenseView } from "../range";

type Filters = Omit<ExpenseView, "problem">;

const GROUPS: readonly ExpenseGroup[] = ["bill", "repair", "supply", "other"];
const PROPERTY_LABELS = { from: "From", to: "To" };
const RANGE_ID = "expense-range";
const GROUP_ITEMS = [
  { value: "", label: "All groups" },
  ...expenseGroupValues.map((group) => ({ value: group, label: EXPENSE_GROUP_LABEL[group] })),
];
function propertyChoices(properties: { id: string; name: string }[]) {
  return [
    { value: "", label: "All properties" },
    ...properties.map((property) => ({ value: property.id, label: property.name })),
  ];
}

const CATEGORY_ITEMS = [
  { value: "", label: "All categories" },
  ...expenseCategoryValues.map((category) => ({
    value: category,
    label: EXPENSE_CATEGORY_LABEL[category],
  })),
];

export function ExpenseFilters({
  view,
  properties,
  presets,
  defaultRange,
}: {
  view: Filters;
  properties: { id: string; name: string }[];
  presets: DateRangePreset[];
  defaultRange: AnalyticsRange;
}) {
  const router = useRouter();
  const go = useCallback(
    (next: Partial<Filters>) => router.push(expenseHref({ ...view, ...next })),
    [router, view],
  );
  const onProperty = useCallback((value: string) => go({ propertyId: value }), [go]);
  const onGroup = useCallback(
    (value: string) =>
      go({
        group: (expenseGroupValues as readonly string[]).includes(value)
          ? (value as ExpenseGroup)
          : "",
      }),
    [go],
  );
  const onCategory = useCallback(
    (value: string) => go({ category: isExpenseCategory(value) ? value : "" }),
    [go],
  );
  const onRange = useCallback(
    (next: DateRangeValue | null) => go({ range: next ?? defaultRange }),
    [go, defaultRange],
  );
  const propertyChange = useSelectChange(onProperty);
  const groupChange = useSelectChange(onGroup);
  const categoryChange = useSelectChange(onCategory);
  const clearHref = expenseHref({
    ...view,
    propertyId: "",
    group: "",
    category: "",
    range: defaultRange,
  });

  return (
    <div className="flex flex-wrap items-end gap-3">
      <Field className="w-full sm:w-52">
        <FieldLabel>Property</FieldLabel>
        <Select
          items={propertyChoices(properties)}
          value={view.propertyId}
          onValueChange={propertyChange}
        >
          <SelectTrigger>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {propertyChoices(properties).map((item) => (
              <SelectItem key={item.value} value={item.value}>
                {item.label}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </Field>

      <Field className="w-full sm:w-44">
        <FieldLabel>Group</FieldLabel>
        <Select items={GROUP_ITEMS} value={view.group} onValueChange={groupChange}>
          <SelectTrigger>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {GROUP_ITEMS.map((item) => (
              <SelectItem key={item.value} value={item.value}>
                {item.label}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </Field>

      <Field className="w-full sm:w-56">
        <FieldLabel>Category</FieldLabel>
        <Select items={CATEGORY_ITEMS} value={view.category} onValueChange={categoryChange}>
          <SelectTrigger>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="">All categories</SelectItem>
            {GROUPS.map((group) => (
              <SelectGroup key={group}>
                <SelectGroupLabel>{EXPENSE_GROUP_LABEL[group]}</SelectGroupLabel>
                {expenseCategoriesIn(group).map((category: ExpenseCategory) => (
                  <SelectItem key={category} value={category}>
                    {EXPENSE_CATEGORY_LABEL[category]}
                  </SelectItem>
                ))}
              </SelectGroup>
            ))}
          </SelectContent>
        </Select>
      </Field>

      <Field className="w-full sm:w-80">
        <FieldLabel htmlFor={RANGE_ID}>Dates</FieldLabel>
        <DateRangePicker
          id={RANGE_ID}
          label="Dates"
          labels={PROPERTY_LABELS}
          value={view.range}
          onChange={onRange}
          presets={presets}
          minNights={1}
          maxNights={EXPENSE_MAX_DAYS}
          unit="day"
        />
      </Field>

      <Link
        href={clearHref}
        className="inline-flex min-h-11 items-center px-2 font-sans text-body-sm font-medium text-ink underline underline-offset-4"
      >
        Clear
      </Link>
    </div>
  );
}
