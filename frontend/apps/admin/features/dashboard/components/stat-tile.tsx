import Link from "next/link";
import type { CSSProperties, ReactNode } from "react";

import { Card, cn, MonoLabel } from "@superhost/ui";

export function StatTile({
  label,
  value,
  hint,
  href,
  children,
}: {
  label: string;
  value: string | number;
  hint?: ReactNode;
  href?: string;
  children?: ReactNode;
}) {
  const body = (
    <Card
      size="sm"
      className={cn(
        "flex h-full flex-col gap-3 transition-transform duration-fast ease-out-quart motion-reduce:transition-none",
        href && "hover:-translate-y-0.5",
      )}
    >
      <MonoLabel>{label}</MonoLabel>
      <span className="font-display text-heading leading-[0.9] tracking-[-0.03em] text-ink uppercase tabular-nums md:text-heading-lg">
        {value}
      </span>
      {hint ? <div className="font-sans text-body-sm text-slate">{hint}</div> : null}
      {children}
    </Card>
  );

  if (!href) return body;
  return (
    <Link href={href} className="block h-full rounded-card-sm focus-visible:outline-offset-4">
      {body}
    </Link>
  );
}

export function OccupancyTile({
  percent,
  bookedNights,
  availableNights,
}: {
  percent: number;
  bookedNights: number;
  availableNights: number;
}) {
  const clamped = Math.min(100, Math.max(0, percent));
  return (
    <Card
      size="sm"
      tone="ink"
      className="flex h-full flex-col gap-3"
      aria-label={`Occupancy, next 30 nights: ${percent} percent`}
    >
      <MonoLabel tone="inverse">Occupancy, next 30 nights</MonoLabel>
      <span className="font-display text-heading leading-[0.9] tracking-[-0.03em] text-paper uppercase tabular-nums md:text-heading-lg">
        {percent.toFixed(1)}%
      </span>
      <div role="presentation" className="h-2 w-full overflow-hidden rounded-full bg-umber">
        <div className="h-full rounded-full bg-sandy" style={fillStyle(clamped)} />
      </div>
      <p className="m-0 font-sans text-body-sm text-mortar">
        {bookedNights} of {availableNights} nights booked
      </p>
    </Card>
  );
}

function fillStyle(percent: number): CSSProperties {
  return { width: `${percent}%` };
}
