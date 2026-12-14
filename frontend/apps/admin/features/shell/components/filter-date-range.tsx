"use client";

import { useState } from "react";

import { DateRangePicker, type DateRangeValue } from "@superhost/ui";

export function FilterDateRange({
  id,
  label,
  names,
  halves,
  value,
}: {
  id?: string;
  label: string;
  names: { from: string; to: string };
  halves: { from: string; to: string };
  value: DateRangeValue | null;
}) {
  const [range, setRange] = useState<DateRangeValue | null>(value);
  return (
    <DateRangePicker
      id={id}
      label={label}
      names={names}
      labels={halves}
      value={range}
      onChange={setRange}
    />
  );
}
