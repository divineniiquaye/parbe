"use client";

import { useRouter } from "next/navigation";
import { useCallback, useEffect, useMemo, useState, useSyncExternalStore } from "react";

import type { CalendarView, Timeline } from "@superhost/validation";

import { addDays, type CalendarBar, type CalendarEntry, calendarHref, monthStart } from "../layout";
import { CalendarSheet, type ListingOption, type SheetSelection } from "./calendar-sheet";
import { CalendarToolbar } from "./calendar-toolbar";
import { MonthView } from "./month-view";
import { type TimelineRow, TimelineView } from "./timeline-view";

/*
 * The calendar client shell. The URL carries the view (`?view=timeline|month`); without one the
 * width decides — timeline from 1024 px, month below — and the chosen view is written back so a
 * shared link always lands on the same screen.
 */

const VIEWPORT_QUERY = "(min-width: 1024px)";

function subscribeViewport(onChange: () => void) {
  const media = window.matchMedia(VIEWPORT_QUERY);
  media.addEventListener("change", onChange);
  return () => media.removeEventListener("change", onChange);
}

function isWide() {
  return window.matchMedia(VIEWPORT_QUERY).matches;
}

const WIDE_ON_SERVER = () => true;

export interface BoardProperty {
  id: string;
  name: string;
  bedrooms: number;
  maxGuests: number;
}

export function CalendarBoard({
  view,
  from,
  to,
  month,
  today,
  timeline,
  monthProperty,
  monthEntries,
  properties,
  propertyIds,
  sources,
  listings,
  canManage,
}: {
  view: CalendarView | null;
  from: string;
  to: string;
  month: string;
  today: string;
  timeline: Timeline | null;
  monthProperty: { id: string; name: string } | null;
  monthEntries: CalendarEntry[];
  properties: BoardProperty[];
  propertyIds: string[];
  sources: string[];
  listings: ListingOption[];
  canManage: boolean;
}) {
  const router = useRouter();
  const wide = useSyncExternalStore(subscribeViewport, isWide, WIDE_ON_SERVER);
  const rows = useMemo<TimelineRow[]>(() => {
    return (timeline?.properties ?? []).map((property) => {
      const meta = properties.find((candidate) => candidate.id === property.id);
      return {
        id: property.id,
        name: property.name,
        bedrooms: meta?.bedrooms ?? 0,
        maxGuests: meta?.maxGuests ?? 0,
        published: property.published,
        entries: property.entries,
      };
    });
  }, [properties, timeline]);

  const resolved: CalendarView = view ?? (wide ? "timeline" : "month");
  const [selection, setSelection] = useState<SheetSelection | null>(null);

  useEffect(() => {
    if (view !== null) return;
    router.replace(calendarHref({ view: resolved, from, to, month, propertyIds, sources }));
  }, [from, month, propertyIds, resolved, router, sources, to, view]);

  const openBar = useCallback((propertyId: string, bar: CalendarBar) => {
    setSelection({ kind: "entry", propertyId, bar });
  }, []);
  const selectRange = useCallback(
    (propertyId: string, range: { from: string; to: string }) => {
      if (!canManage) return;
      setSelection({ kind: "range", propertyId, from: range.from, to: range.to });
    },
    [canManage],
  );
  const onSheetOpenChange = useCallback((open: boolean) => {
    if (!open) setSelection(null);
  }, []);
  const blockDates = useCallback(() => {
    if (!canManage) return;
    // With "All properties" selected the sheet opens with a property picker; a clicked cell knows
    // its home already. A single-home org needs no picker either.
    const propertyId =
      propertyIds[0] ?? (properties.length === 1 ? (properties[0]?.id ?? null) : null);
    const start = today >= from && today < to ? today : from;
    setSelection({ kind: "range", propertyId, from: start, to: addDays(start, 1) });
  }, [canManage, from, properties, propertyIds, to, today]);

  const activeMonthProperty = useMemo(
    () =>
      monthProperty ?? {
        id: rows[0]?.id ?? "",
        name: rows[0]?.name ?? "Property",
      },
    [monthProperty, rows],
  );

  return (
    // `isolate` keeps the toolbar and grid z-indexes inside this page, so the Sheet portal (a body
    // child) always paints above them (design-tokens.md §7.2).
    <div className="isolate flex min-w-0 flex-col">
      <CalendarToolbar
        view={resolved}
        from={from}
        to={to}
        month={month}
        today={today}
        properties={properties}
        propertyIds={propertyIds}
        monthPropertyId={monthProperty?.id ?? ""}
        sources={sources}
        onBlockDates={blockDates}
        canManage={canManage}
      />

      {resolved === "timeline" ? (
        <TimelineView
          from={from}
          to={to}
          today={today}
          properties={rows}
          sources={sources}
          onOpenBar={openBar}
          onSelectRange={selectRange}
        />
      ) : (
        <MonthView
          month={monthStart(month)}
          today={today}
          property={activeMonthProperty}
          entries={monthEntries}
          onOpenBar={openBar}
          onSelectRange={selectRange}
        />
      )}

      <CalendarSheet
        selection={selection}
        onOpenChange={onSheetOpenChange}
        properties={properties}
        listings={listings}
        canManage={canManage}
      />
    </div>
  );
}
