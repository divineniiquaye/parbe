import { useMemo } from "react";

import { cn } from "./cn";

export interface MeterBarProps {
  label: string;
  value: number;
  max: number;
  valueText?: string;
  className?: string;
}

const NUMBER = new Intl.NumberFormat("en-GB", { maximumFractionDigits: 2 });

export function MeterBar({ label, value, max, valueText, className }: MeterBarProps) {
  const ceiling = Number.isFinite(max) && max > 0 ? max : 0;
  const number = Number.isFinite(value) ? value : 0;
  const clamped = Math.min(Math.max(number, 0), ceiling);
  const fraction = ceiling > 0 ? clamped / ceiling : 0;
  const shown = valueText ?? NUMBER.format(number);
  // A memoised style object: the repo's lint forbids a fresh object in JSX (react-perf). `useMemo` is a
  // plain call in a server component, so the file needs no "use client".
  const fill = useMemo(() => ({ width: `${fraction * 100}%` }), [fraction]);

  return (
    <div className={cn("flex min-w-0 flex-col gap-1.5", className)}>
      <div className="flex min-w-0 flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
        <span className="min-w-0 break-words font-sans text-body-sm text-ink">{label}</span>
        <span className="min-w-0 break-words text-right font-mono text-body-sm text-ink">
          {shown}
        </span>
      </div>
      <div
        role="meter"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={ceiling}
        aria-valuenow={clamped}
        aria-valuetext={shown}
        className="h-2 w-full overflow-hidden bg-mist outline-1 -outline-offset-1 outline-mortar"
      >
        <div className="h-full bg-ink" style={fill} />
      </div>
    </div>
  );
}
