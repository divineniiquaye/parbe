"use client";

import { useRouter } from "next/navigation";
import { useCallback, useMemo } from "react";

import { DateRangePicker, type DateRangeValue } from "@superhost/ui";
import { ANALYTICS_MAX_DAYS, type AnalyticsRange } from "@superhost/validation";

import { analyticsHref, analyticsPresetOptions, type AnalyticsTab } from "../range";

const NAMES = { from: "from", to: "to" };
const LABELS = { from: "From", to: "To" };

export function AnalyticsRangePicker({
  value,
  today,
  tab,
}: {
  value: AnalyticsRange;
  today: string;
  tab: AnalyticsTab;
}) {
  const router = useRouter();
  const presets = useMemo(() => analyticsPresetOptions(today), [today]);
  const change = useCallback(
    (next: DateRangeValue | null) => {
      router.push(analyticsHref(tab, next));
    },
    [router, tab],
  );

  return (
    <DateRangePicker
      className="w-full"
      label="Report dates"
      names={NAMES}
      labels={LABELS}
      value={value}
      onChange={change}
      presets={presets}
      minNights={1}
      maxNights={ANALYTICS_MAX_DAYS}
    />
  );
}
