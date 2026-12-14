"use client";

import { useMemo } from "react";

import { BarChart, type BarChartRow } from "@superhost/ui";
import { formatAnalyticsAmount } from "@superhost/validation";

import { FINANCE_SERIES } from "../finance";

export function MoneyBarChart({
  currency,
  data,
  title,
}: {
  currency: string;
  data: readonly BarChartRow[];
  title: string;
}) {
  const format = useMemo(
    () => (value: number) => formatAnalyticsAmount(value, currency),
    [currency],
  );

  return <BarChart data={data} series={FINANCE_SERIES} valueFormat={format} title={title} />;
}
