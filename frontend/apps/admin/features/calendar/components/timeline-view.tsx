"use client";

import {
  type KeyboardEvent,
  type MouseEvent,
  type PointerEvent as ReactPointerEvent,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import { cn, MonoLabel } from "@superhost/ui";

import {
  addDays,
  barPlacement,
  type CalendarBar,
  type CalendarEntry,
  dayNumber,
  entryCovering,
  filterBySource,
  isWeekend,
  monthGroups,
  nightStates,
  pickRange,
  rangeIsFree,
  type RangeSelection,
  toBars,
  weekdayName,
  windowDates,
} from "../layout";
import { TimelineBar } from "./entry-bar";

/* The booking chart of design-tokens.md §7.2: sticky property column, one column per day, bars
 * from midpoint to midpoint. Horizontal scrolling stays inside the card. */

const PROPERTY_COLUMN_PX = 220;
const DAY_MIN_PX = 44;
const TODAY_RULE = "before:absolute before:inset-y-0 before:left-0 before:w-0.5 before:bg-clay";
const PROPERTY_COLUMN_STYLE = { width: `${PROPERTY_COLUMN_PX}px` };
const DAY_AREA_STYLE = { gridColumn: "2 / -1" };
const PROPERTY_HEADER_STYLE = { gridColumn: "1" };

export interface TimelineRow {
  id: string;
  name: string;
  bedrooms: number;
  maxGuests: number;
  published: boolean;
  entries: CalendarEntry[];
}

interface FocusCell {
  propertyId: string;
  date: string;
}

interface Band {
  propertyId: string;
  left: number;
  width: number;
}

export function TimelineView({
  from,
  to,
  today,
  properties,
  sources,
  onOpenBar,
  onSelectRange,
}: {
  from: string;
  to: string;
  today: string;
  properties: TimelineRow[];
  sources: string[];
  onOpenBar: (propertyId: string, bar: CalendarBar) => void;
  onSelectRange: (propertyId: string, range: RangeSelection) => void;
}) {
  const days = useMemo(() => windowDates(from, to), [from, to]);
  const groups = useMemo(() => monthGroups(days), [days]);
  const states = useMemo(
    () =>
      new Map(
        properties.map((property) => [
          property.id,
          nightStates(filterBySource(property.entries, sources), from, to),
        ]),
      ),
    [properties, sources, from, to],
  );

  const firstDate = days[0] ?? from;
  const lastDate = days[days.length - 1] ?? from;
  const [focus, setFocus] = useState<FocusCell>(() => ({
    propertyId: properties[0]?.id ?? "",
    date: today >= firstDate && today <= lastDate ? today : firstDate,
  }));
  const [anchor, setAnchor] = useState<FocusCell | null>(null);
  const [hover, setHover] = useState<string | null>(null);
  const [drag, setDrag] = useState<{ propertyId: string; start: string; current: string } | null>(
    null,
  );
  const dragRef = useRef<{ propertyId: string; start: string; current: string } | null>(null);
  const suppressClick = useRef(false);
  const gridRef = useRef<HTMLDivElement>(null);

  const columnTemplate = useMemo(
    () => `${PROPERTY_COLUMN_PX}px repeat(${days.length}, minmax(${DAY_MIN_PX}px, 1fr))`,
    [days.length],
  );
  const dayTemplate = useMemo(
    () => `repeat(${days.length}, minmax(${DAY_MIN_PX}px, 1fr))`,
    [days.length],
  );
  const gridStyle = useMemo(
    () => ({
      minWidth: `${PROPERTY_COLUMN_PX + days.length * DAY_MIN_PX}px`,
      gridTemplateColumns: columnTemplate,
    }),
    [columnTemplate, days.length],
  );
  const rowStyle = useMemo(() => ({ gridTemplateColumns: columnTemplate }), [columnTemplate]);
  const dayStyle = useMemo(() => ({ gridTemplateColumns: dayTemplate }), [dayTemplate]);

  const isFree = useCallback(
    (propertyId: string, date: string) => states.get(propertyId)?.get(date) === "free",
    [states],
  );

  const focusCell = useCallback((propertyId: string, date: string) => {
    setFocus({ propertyId, date });
    requestAnimationFrame(() => {
      gridRef.current?.querySelector<HTMLElement>(`[data-cell="${propertyId}|${date}"]`)?.focus();
    });
  }, []);

  const openAt = useCallback(
    (propertyId: string, date: string) => {
      const row = properties.find((candidate) => candidate.id === propertyId);
      const covering = row
        ? entryCovering(toBars(filterBySource(row.entries, sources), row.id), date)
        : null;
      if (covering) {
        onOpenBar(propertyId, covering);
        return true;
      }
      return false;
    },
    [onOpenBar, properties, sources],
  );

  const activate = useCallback(
    (propertyId: string, date: string) => {
      if (openAt(propertyId, date)) return;
      const next = pickRange(anchor?.propertyId === propertyId ? anchor.date : null, date);
      if (next.range === null) {
        setAnchor({ propertyId, date });
        return;
      }
      setAnchor(null);
      onSelectRange(propertyId, next.range);
    },
    [anchor, onSelectRange, openAt],
  );

  const onKeyDown = useCallback(
    (event: KeyboardEvent<HTMLDivElement>) => {
      const target = event.target as HTMLElement;
      if (target !== event.currentTarget && target.getAttribute("role") !== "gridcell") return;
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        activate(focus.propertyId, focus.date);
        return;
      }
      if (event.key === "Escape") {
        setAnchor(null);
        setDrag(null);
        dragRef.current = null;
        return;
      }
      if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) {
        return;
      }
      event.preventDefault();
      const rowIndex = properties.findIndex((row) => row.id === focus.propertyId);
      if (event.key === "ArrowLeft") focusCell(focus.propertyId, addDays(focus.date, -1));
      else if (event.key === "ArrowRight") focusCell(focus.propertyId, addDays(focus.date, 1));
      else if (event.key === "ArrowUp") {
        const up = properties[Math.max(rowIndex - 1, 0)];
        if (up) focusCell(up.id, focus.date);
      } else if (event.key === "ArrowDown") {
        const down = properties[Math.min(rowIndex + 1, properties.length - 1)];
        if (down) focusCell(down.id, focus.date);
      } else if (event.key === "Home") focusCell(focus.propertyId, firstDate);
      else focusCell(focus.propertyId, lastDate);
    },
    [activate, firstDate, focus, focusCell, lastDate, properties],
  );

  const onPointerDown = useCallback(
    (propertyId: string, date: string, event: ReactPointerEvent<HTMLButtonElement>) => {
      if (event.button !== 0 || event.pointerType === "touch") return;
      if (!isFree(propertyId, date)) return;
      dragRef.current = { propertyId, start: date, current: date };
      setDrag({ propertyId, start: date, current: date });
    },
    [isFree],
  );

  const onPointerEnter = useCallback((propertyId: string, date: string) => {
    setHover(date);
    const current = dragRef.current;
    if (!current || current.propertyId !== propertyId) return;
    current.current = date;
    setDrag({ ...current });
  }, []);

  useEffect(() => {
    const finish = () => {
      const current = dragRef.current;
      dragRef.current = null;
      setDrag(null);
      if (!current || current.start === current.current) return;
      suppressClick.current = true;
      const first = current.start <= current.current ? current.start : current.current;
      const last = current.start <= current.current ? current.current : current.start;
      const end = addDays(last, 1);
      const free = states.get(current.propertyId);
      if (free && rangeIsFree(first, end, (date) => free.get(date) === "free")) {
        onSelectRange(current.propertyId, { from: first, to: end });
      }
    };
    const cancel = () => {
      dragRef.current = null;
      setDrag(null);
    };
    window.addEventListener("pointerup", finish);
    window.addEventListener("pointercancel", cancel);
    return () => {
      window.removeEventListener("pointerup", finish);
      window.removeEventListener("pointercancel", cancel);
    };
  }, [onSelectRange, states]);

  const onCellClick = useCallback(
    (propertyId: string, date: string, event: MouseEvent<HTMLButtonElement>) => {
      if (suppressClick.current) {
        suppressClick.current = false;
        return;
      }
      if (event.detail > 1) return;
      activate(propertyId, date);
    },
    [activate],
  );

  const band = useMemo<Band | null>(() => {
    const propertyId = drag?.propertyId ?? anchor?.propertyId;
    if (!propertyId) return null;
    const start = drag?.start ?? anchor?.date;
    const end =
      drag?.current ?? (hover && anchor?.propertyId === propertyId ? hover : anchor?.date);
    if (!start || !end) return null;
    const low = days.indexOf(start <= end ? start : end);
    const high = days.indexOf(start <= end ? end : start);
    if (low === -1 || high === -1) return null;
    return {
      propertyId,
      left: (low / days.length) * 100,
      width: ((high - low + 1) / days.length) * 100,
    };
  }, [anchor, days, drag, hover]);

  if (days.length === 0) return null;

  return (
    <div className="rounded-card-sm bg-paper p-3 md:p-4">
      <div
        ref={gridRef}
        role="grid"
        tabIndex={-1}
        aria-label="Calendar timeline"
        aria-rowcount={properties.length + 1}
        aria-colcount={days.length + 1}
        onKeyDown={onKeyDown}
        className={cn(
          "overflow-x-auto overscroll-x-contain",
          properties.length > 12 && "max-h-[70vh] overflow-y-auto",
        )}
      >
        <div className="w-full" style={gridStyle}>
          <div className="sticky top-0 z-20 bg-paper" role="presentation">
            <div role="row" className="grid" style={rowStyle}>
              <div
                role="columnheader"
                className="sticky left-0 z-30 flex items-end bg-paper px-3 pb-1"
                style={PROPERTY_HEADER_STYLE}
              >
                <MonoLabel>Timeline</MonoLabel>
              </div>
              {groups.map((group) => (
                <MonthLabelCell
                  key={`${group.label}-${group.start}`}
                  label={group.label}
                  start={group.start}
                  span={group.span}
                />
              ))}
            </div>
            <div role="row" className="grid border-b border-mortar" style={rowStyle}>
              <div
                role="columnheader"
                className="sticky left-0 z-30 bg-paper px-3 py-2"
                style={PROPERTY_HEADER_STYLE}
              >
                <span className="sr-only">Property</span>
              </div>
              {days.map((date) => (
                <DayHeader
                  key={date}
                  date={date}
                  today={date === today}
                  weekend={isWeekend(date)}
                />
              ))}
            </div>
          </div>

          {properties.map((row) => (
            <TimelineRowView
              key={row.id}
              row={row}
              days={days}
              sources={sources}
              from={from}
              to={to}
              today={today}
              focus={focus}
              anchor={anchor}
              band={band}
              states={states.get(row.id)}
              rowStyle={rowStyle}
              dayStyle={dayStyle}
              onFocusCell={focusCell}
              onPointerDown={onPointerDown}
              onPointerEnter={onPointerEnter}
              onClickCell={onCellClick}
              onOpenBar={onOpenBar}
            />
          ))}
        </div>
      </div>
    </div>
  );
}

function MonthLabelCell({ label, start, span }: { label: string; start: number; span: number }) {
  const style = useMemo(() => ({ gridColumn: `${start + 2} / span ${span}` }), [start, span]);
  return (
    <div
      className="border-b border-mortar px-2 pb-1 font-mono text-caption uppercase text-slate"
      style={style}
    >
      {label}
    </div>
  );
}

function DayHeader({ date, today, weekend }: { date: string; today: boolean; weekend: boolean }) {
  return (
    <div
      role="columnheader"
      aria-label={date}
      className={cn(
        "relative flex flex-col items-center justify-center gap-0.5 border-r border-mortar/60 py-2",
        weekend && "bg-mist",
        today && TODAY_RULE,
      )}
    >
      <span className="font-mono text-caption uppercase text-slate">{weekdayName(date)}</span>
      <span className="font-mono text-body-sm tabular-nums text-ink">{dayNumber(date)}</span>
      {today ? (
        <span
          aria-hidden="true"
          className="absolute right-1.5 top-1.5 size-1.5 rounded-full bg-clay"
        />
      ) : null}
    </div>
  );
}

function TimelineRowView({
  row,
  days,
  sources,
  from,
  to,
  today,
  focus,
  anchor,
  band,
  states,
  rowStyle,
  dayStyle,
  onFocusCell,
  onPointerDown,
  onPointerEnter,
  onClickCell,
  onOpenBar,
}: {
  row: TimelineRow;
  days: string[];
  sources: string[];
  from: string;
  to: string;
  today: string;
  focus: FocusCell;
  anchor: FocusCell | null;
  band: Band | null;
  states: Map<string, "free" | "booked" | "blocked"> | undefined;
  rowStyle: { gridTemplateColumns: string };
  dayStyle: { gridTemplateColumns: string };
  onFocusCell: (propertyId: string, date: string) => void;
  onPointerDown: (
    propertyId: string,
    date: string,
    event: ReactPointerEvent<HTMLButtonElement>,
  ) => void;
  onPointerEnter: (propertyId: string, date: string) => void;
  onClickCell: (propertyId: string, date: string, event: MouseEvent<HTMLButtonElement>) => void;
  onOpenBar: (propertyId: string, bar: CalendarBar) => void;
}) {
  const bars = useMemo(
    () => toBars(filterBySource(row.entries, sources), row.id),
    [row.entries, row.id, sources],
  );
  const openBar = useCallback((bar: CalendarBar) => onOpenBar(row.id, bar), [onOpenBar, row.id]);
  const rowBand = band?.propertyId === row.id ? band : null;

  return (
    <div role="row" className="grid h-14 border-b border-mortar last:border-b-0" style={rowStyle}>
      <div
        className="sticky left-0 z-10 flex min-w-0 flex-col justify-center gap-0.5 overflow-hidden border-r border-mortar bg-paper px-3"
        style={PROPERTY_COLUMN_STYLE}
      >
        <span className="flex min-w-0 items-center gap-1.5">
          <span className="truncate font-sans text-body-sm font-medium text-ink" title={row.name}>
            {row.name}
          </span>
          {row.published ? (
            <span className="shrink-0 rounded-tag border border-slate px-1 font-mono text-[10px] uppercase leading-4 text-slate">
              Web
            </span>
          ) : null}
        </span>
        <span className="font-mono text-caption uppercase text-slate">
          {row.bedrooms} bd · {row.maxGuests} guests
        </span>
      </div>
      <div className="relative min-w-0" style={DAY_AREA_STYLE}>
        <div role="presentation" className="grid" style={dayStyle}>
          {days.map((date) => (
            <TimelineCell
              key={date}
              propertyId={row.id}
              propertyName={row.name}
              date={date}
              today={date === today}
              weekend={isWeekend(date)}
              state={states?.get(date) ?? "free"}
              focused={focus.propertyId === row.id && focus.date === date}
              anchored={anchor?.propertyId === row.id && anchor.date === date}
              onFocusCell={onFocusCell}
              onPointerDown={onPointerDown}
              onPointerEnter={onPointerEnter}
              onClickCell={onClickCell}
            />
          ))}
        </div>
        <div className="pointer-events-none absolute inset-0">
          {rowBand ? <SelectionBand left={rowBand.left} width={rowBand.width} /> : null}
          {bars.map((bar) => (
            <TimelineBarFor
              key={`${bar.key}-${from}`}
              bar={bar}
              from={from}
              to={to}
              onOpen={openBar}
            />
          ))}
        </div>
      </div>
    </div>
  );
}

function TimelineCell({
  propertyId,
  propertyName,
  date,
  today,
  weekend,
  state,
  focused,
  anchored,
  onFocusCell,
  onPointerDown,
  onPointerEnter,
  onClickCell,
}: {
  propertyId: string;
  propertyName: string;
  date: string;
  today: boolean;
  weekend: boolean;
  state: "free" | "booked" | "blocked";
  focused: boolean;
  anchored: boolean;
  onFocusCell: (propertyId: string, date: string) => void;
  onPointerDown: (
    propertyId: string,
    date: string,
    event: ReactPointerEvent<HTMLButtonElement>,
  ) => void;
  onPointerEnter: (propertyId: string, date: string) => void;
  onClickCell: (propertyId: string, date: string, event: MouseEvent<HTMLButtonElement>) => void;
}) {
  const onFocus = useCallback(() => onFocusCell(propertyId, date), [date, onFocusCell, propertyId]);
  const onDown = useCallback(
    (event: ReactPointerEvent<HTMLButtonElement>) => onPointerDown(propertyId, date, event),
    [date, onPointerDown, propertyId],
  );
  const onEnter = useCallback(
    () => onPointerEnter(propertyId, date),
    [date, onPointerEnter, propertyId],
  );
  const onClick = useCallback(
    (event: MouseEvent<HTMLButtonElement>) => onClickCell(propertyId, date, event),
    [date, onClickCell, propertyId],
  );
  return (
    <button
      type="button"
      role="gridcell"
      data-cell={`${propertyId}|${date}`}
      aria-label={`${propertyName}, ${date}, ${state}`}
      aria-selected={anchored || undefined}
      tabIndex={focused ? 0 : -1}
      className={cn(
        "relative h-14 w-full min-w-0 cursor-pointer border-r border-mortar/60 focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-clay",
        weekend && "bg-mist",
        today && TODAY_RULE,
        anchored && "outline-2 outline-offset-[-2px] outline-clay",
      )}
      onFocus={onFocus}
      onPointerDown={onDown}
      onPointerEnter={onEnter}
      onClick={onClick}
    />
  );
}

function SelectionBand({ left, width }: { left: number; width: number }) {
  const style = useMemo(() => ({ left: `${left}%`, width: `${width}%` }), [left, width]);
  return <div aria-hidden="true" className="absolute inset-y-1 bg-sandy/60" style={style} />;
}

function TimelineBarFor({
  bar,
  from,
  to,
  onOpen,
}: {
  bar: CalendarBar;
  from: string;
  to: string;
  onOpen: (bar: CalendarBar) => void;
}) {
  const placement = useMemo(() => barPlacement(bar, from, to), [bar, from, to]);
  return <TimelineBar bar={bar} left={placement.left} right={placement.right} onOpen={onOpen} />;
}
