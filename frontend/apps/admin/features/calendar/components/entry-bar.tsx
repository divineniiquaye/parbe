"use client";

import { type MouseEvent, useCallback, useMemo } from "react";

import { HoldCountdown } from "@/features/reservations";
import { cn } from "@superhost/ui";

import { type BarStyle, barStyleOf, type CalendarBar } from "../layout";

/* The §7.2 bar palette, in one place so the calendar, the legend and the agenda never drift. */

const HATCH = "repeating-linear-gradient(45deg, var(--color-mortar) 0 1px, transparent 1px 6px)";

export function barVisual(style: BarStyle): { className: string; hatch: boolean } {
  switch (style) {
    case "request":
      return {
        className: "border-[1.5px] border-dashed border-ink bg-terracotta text-ink",
        hatch: false,
      };
    case "tentative":
      return {
        className: "border-[1.5px] border-dashed border-ink bg-paper text-ink",
        hatch: false,
      };
    case "checked_out":
      return { className: "bg-sand text-ink", hatch: false };
    case "block":
      return { className: "border border-taupe bg-mist text-slate", hatch: true };
    default:
      return { className: "bg-ink text-paper", hatch: false };
  }
}

const HATCH_STYLE = { backgroundImage: HATCH };

export function hatchStyle(hatched: boolean) {
  return hatched ? HATCH_STYLE : undefined;
}

function sourceTag(bar: CalendarBar): "ICAL" | "WEB" | null {
  if (bar.source === "ical") return "ICAL";
  if (bar.source === "website") return "WEB";
  return null;
}

function spokenKind(bar: CalendarBar): string {
  if (bar.type === "block") return "Blocked";
  if (bar.status === "tentative") {
    return bar.source === "website" ? "Website request" : "Tentative stay";
  }
  if (bar.status === "checked_out") return "Checked out";
  if (bar.status === "checked_in") return "Stay, checked in";
  return "Confirmed stay";
}

export function barLabel(bar: CalendarBar): string {
  const tag = sourceTag(bar);
  const nights = `${bar.nights} ${bar.nights === 1 ? "night" : "nights"}`;
  const hold = bar.holdExpiresAt ? ", hold running" : "";
  return `${spokenKind(bar)}: ${bar.label}, ${bar.start} to ${bar.end}, ${nights}${hold}${
    tag ? `, from ${tag}` : ""
  }`;
}

function barPosition(left: number, right: number): { left: string; width: string } {
  return { left: `${left}%`, width: `${Math.max(right - left, 0)}%` };
}

export function TimelineBar({
  bar,
  left,
  right,
  onOpen,
}: {
  bar: CalendarBar;
  left: number;
  right: number;
  onOpen: (bar: CalendarBar) => void;
}) {
  const visual = barVisual(barStyleOf(bar));
  const tag = sourceTag(bar);
  const label = barLabel(bar);
  const open = useCallback(() => onOpen(bar), [bar, onOpen]);
  const placement = useMemo(() => barPosition(left, right), [left, right]);
  const hatch = useMemo(() => hatchStyle(visual.hatch), [visual.hatch]);
  return (
    <button
      type="button"
      onClick={open}
      title={label}
      aria-label={label}
      className="pointer-events-auto absolute top-1.5 flex h-11 min-w-0 cursor-pointer items-center px-0.5 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay"
      style={placement}
    >
      <span
        className={cn(
          "@container flex h-8 w-full min-w-0 items-center gap-1 overflow-hidden rounded-btn-sm px-1.5 font-mono text-caption uppercase",
          visual.className,
        )}
        style={hatch}
      >
        {tag ? <BarTag>{tag}</BarTag> : null}
        <BarText bar={bar} />
      </span>
    </button>
  );
}

export function MonthBar({
  bar,
  left,
  right,
  onOpen,
}: {
  bar: CalendarBar;
  left: number;
  right: number;
  onOpen: (bar: CalendarBar) => void;
}) {
  const visual = barVisual(barStyleOf(bar));
  const tag = sourceTag(bar);
  const label = barLabel(bar);
  const placement = useMemo(() => barPosition(left, right), [left, right]);
  const hatch = useMemo(() => hatchStyle(visual.hatch), [visual.hatch]);
  const open = useCallback(
    (event: MouseEvent) => {
      event.stopPropagation();
      onOpen(bar);
    },
    [bar, onOpen],
  );
  return (
    <button
      type="button"
      onClick={open}
      title={label}
      aria-label={label}
      className="pointer-events-auto absolute flex h-8 min-w-0 items-center focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay"
      style={placement}
    >
      <span
        className={cn(
          "flex h-6 w-full min-w-0 items-center gap-1 overflow-hidden rounded-btn-sm px-1 font-mono text-caption uppercase",
          visual.className,
        )}
        style={hatch}
      >
        {tag ? <BarTag>{tag}</BarTag> : null}
        <BarText bar={bar} compact />
      </span>
    </button>
  );
}

export function EntryPill({
  bar,
  onOpen,
}: {
  bar: CalendarBar;
  onOpen: (bar: CalendarBar) => void;
}) {
  const visual = barVisual(barStyleOf(bar));
  const tag = sourceTag(bar);
  const label = barLabel(bar);
  const hatch = useMemo(() => hatchStyle(visual.hatch), [visual.hatch]);
  const open = useCallback(() => onOpen(bar), [bar, onOpen]);
  return (
    <button
      type="button"
      onClick={open}
      aria-label={label}
      title={label}
      className={cn(
        "flex min-h-11 w-full min-w-0 cursor-pointer items-center gap-1.5 rounded-btn-sm px-2.5 text-left font-mono text-caption uppercase focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay",
        visual.className,
      )}
      style={hatch}
    >
      {tag ? <BarTag>{tag}</BarTag> : null}
      <BarText bar={bar} />
    </button>
  );
}

function BarTag({ children }: { children: string }) {
  return (
    <span className="hidden shrink-0 rounded-tag border border-current px-1 text-[10px] leading-4 @[9rem]:inline-flex">
      {children}
    </span>
  );
}

function BarText({ bar, compact = false }: { bar: CalendarBar; compact?: boolean }) {
  if (bar.type === "block") {
    return (
      <>
        <span className="shrink-0 rounded-tag bg-paper px-1 text-slate">Blocked</span>
        <span className={cn("truncate text-slate", compact && "hidden sm:inline")}>
          {bar.label}
        </span>
      </>
    );
  }
  if (bar.status === "tentative" && bar.source === "website") {
    // The countdown outranks the guest name: a narrow bar must still say how long the hold lasts.
    return (
      <>
        <span className="shrink-0">Request</span>
        <HoldCountdown holdExpiresAt={bar.holdExpiresAt} className="shrink-0 text-ink" />
        <span
          className={cn("hidden min-w-0 truncate text-ink @[10rem]:inline", compact && "sm:inline")}
        >
          {bar.label}
        </span>
      </>
    );
  }
  if (bar.status === "tentative") {
    return (
      <>
        <span className="shrink-0">Tentative</span>
        <span className={cn("min-w-0 truncate", compact && "hidden sm:inline")}>{bar.label}</span>
      </>
    );
  }
  return (
    <>
      <span
        className={cn(
          "truncate font-sans text-body-sm font-medium normal-case",
          compact && "hidden sm:inline",
        )}
      >
        {bar.label}
      </span>
      <span className="shrink-0 opacity-70">{bar.nights}n</span>
    </>
  );
}
