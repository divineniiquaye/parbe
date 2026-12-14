"use client";

import { type KeyboardEvent, type MouseEvent, useCallback, useMemo, useState } from "react";

import { buttonClass, cn, MonoLabel, Popover, PopoverContent, PopoverTrigger } from "@superhost/ui";

import {
  addDays,
  agendaDays,
  type CalendarBar,
  type CalendarEntry,
  dayNumber,
  entriesOn,
  monthShort,
  monthWeeks,
  pickRange,
  type RangeSelection,
  toBar,
  weekdayName,
} from "../layout";
import { EntryPill, MonthBar } from "./entry-bar";

/* The month view (design-tokens.md §7.2): 96 px cells from 1024 px, compact below; an agenda list
 * under 768 px, so a phone never scrolls sideways. The palette is the timeline's. */

const WEEKDAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] as const;
const MAX_ENTRIES = 2;
const WEEKDAY_HEADER_STYLE = { gridTemplateColumns: "repeat(7, minmax(0, 1fr))" };
const BAR_ROW_STYLE = { gridTemplateColumns: "repeat(7, minmax(0, 1fr))" };

export function MonthView({
  month,
  today,
  property,
  entries,
  onOpenBar,
  onSelectRange,
}: {
  month: string;
  today: string;
  property: { id: string; name: string };
  entries: CalendarEntry[];
  onOpenBar: (propertyId: string, bar: CalendarBar) => void;
  onSelectRange: (propertyId: string, range: RangeSelection) => void;
}) {
  const weeks = useMemo(
    () => monthWeeks(month, entries, property.id),
    [month, entries, property.id],
  );
  const agenda = useMemo(
    () => agendaDays(month, entries, property.id),
    [month, entries, property.id],
  );
  const firstInMonth = useMemo(
    () => weeks.flatMap((week) => week.days).find((day) => day.inMonth)?.date ?? month,
    [month, weeks],
  );
  const [focus, setFocus] = useState<string>(() =>
    today.startsWith(month.slice(0, 7)) ? today : firstInMonth,
  );
  const [anchor, setAnchor] = useState<string | null>(null);
  const hasFreeDays = weeks.some((week) =>
    week.days.some((day) => day.inMonth && day.state === "free"),
  );

  const open = useCallback(
    (bar: CalendarBar) => onOpenBar(property.id, bar),
    [onOpenBar, property.id],
  );

  const focusDay = useCallback((date: string) => {
    setFocus(date);
    requestAnimationFrame(() => {
      document.querySelector<HTMLButtonElement>(`[data-day="${date}"]`)?.focus();
    });
  }, []);

  const activate = useCallback(
    (date: string) => {
      const covering = entriesOn(entries, date);
      if (covering[0]) {
        onOpenBar(property.id, toBar(covering[0], property.id));
        return;
      }
      const next = pickRange(anchor, date);
      if (next.range === null) {
        setAnchor(date);
        return;
      }
      setAnchor(null);
      onSelectRange(property.id, next.range);
    },
    [anchor, entries, onOpenBar, onSelectRange, property.id],
  );

  const onKeyDown = useCallback(
    (event: KeyboardEvent<HTMLDivElement>) => {
      const target = event.target as HTMLElement;
      if (target !== event.currentTarget && target.getAttribute("role") !== "gridcell") return;
      const step: Record<string, number> = {
        ArrowLeft: -1,
        ArrowRight: 1,
        ArrowUp: -7,
        ArrowDown: 7,
      };
      if (step[event.key] !== undefined) {
        event.preventDefault();
        focusDay(addDays(focus, step[event.key] ?? 0));
        return;
      }
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        activate(focus);
        return;
      }
      if (event.key === "Escape") setAnchor(null);
    },
    [activate, focus, focusDay],
  );

  return (
    <div className="rounded-card-sm bg-paper p-3 md:p-4">
      <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
        <MonoLabel>{property.name} · month</MonoLabel>
        <span className="font-mono text-caption uppercase text-slate">
          {hasFreeDays
            ? "Select two free days to book or block them"
            : "No free days this month. Try another home in the property filter."}
        </span>
      </div>

      <div className="hidden md:block">
        <div className="grid" style={WEEKDAY_HEADER_STYLE} aria-hidden="true">
          {WEEKDAYS.map((day) => (
            <span
              key={day}
              className="border-b border-mortar bg-mist px-2 py-1.5 font-mono text-caption uppercase text-slate"
            >
              {day}
            </span>
          ))}
        </div>
        <div
          role="grid"
          tabIndex={-1}
          aria-label={`${property.name} month calendar`}
          onKeyDown={onKeyDown}
        >
          {weeks.map((week) => (
            <div key={week.weekStart} role="row" className="relative grid" style={BAR_ROW_STYLE}>
              {week.days.map((day) => (
                <MonthDayCell
                  key={day.date}
                  day={day}
                  today={day.date === today}
                  focused={focus === day.date}
                  anchored={anchor === day.date}
                  onFocusDay={focusDay}
                  onActivate={activate}
                  onOpen={open}
                />
              ))}
              <div className="pointer-events-none absolute inset-x-0 bottom-1 top-9">
                {week.bars.map(({ bar, left, right }) => (
                  <MonthBarFor
                    key={`${bar.key}-${week.weekStart}`}
                    bar={bar}
                    left={left}
                    right={right}
                    onOpen={open}
                  />
                ))}
              </div>
            </div>
          ))}
        </div>
      </div>

      <div className="md:hidden">
        {agenda.length === 0 ? (
          <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
            No stays or blocks this month.
          </p>
        ) : (
          <ul className="m-0 flex list-none flex-col gap-3 p-0">
            {agenda.map((day) => (
              <li key={day.date} className="flex flex-col gap-2 rounded-card-sm bg-mist p-3">
                <MonoLabel className="text-ink">
                  {weekdayName(day.date)} {dayNumber(day.date)} {monthShort(day.date)}
                </MonoLabel>
                <div className="flex flex-col gap-1.5">
                  {day.entries.map((entry) => (
                    <EntryPill key={entry.key} bar={entry} onOpen={open} />
                  ))}
                </div>
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}

function MonthDayCell({
  day,
  today,
  focused,
  anchored,
  onFocusDay,
  onActivate,
  onOpen,
}: {
  day: {
    date: string;
    inMonth: boolean;
    weekend: boolean;
    entries: CalendarBar[];
  };
  today: boolean;
  focused: boolean;
  anchored: boolean;
  onFocusDay: (date: string) => void;
  onActivate: (date: string) => void;
  onOpen: (bar: CalendarBar) => void;
}) {
  const onFocus = useCallback(() => onFocusDay(day.date), [day.date, onFocusDay]);
  const onClick = useCallback(
    (event: MouseEvent<HTMLButtonElement>) => {
      if (event.detail > 1) return;
      onActivate(day.date);
    },
    [day.date, onActivate],
  );
  const overflow = Math.max(day.entries.length - MAX_ENTRIES, 0);
  return (
    <div
      className={cn(
        "relative flex min-h-20 flex-col border-r border-b border-mortar/60 last:border-r-0 lg:min-h-24",
        day.weekend && "bg-mist",
      )}
    >
      <button
        type="button"
        role="gridcell"
        data-day={day.date}
        aria-label={`${weekdayName(day.date)} ${day.date}, ${day.entries.length} entries`}
        aria-selected={anchored || undefined}
        tabIndex={focused ? 0 : -1}
        onClick={onClick}
        onFocus={onFocus}
        className="absolute inset-0 cursor-pointer focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-clay"
      />
      <span className="pointer-events-none relative z-10 flex items-center p-1.5 font-mono text-caption tabular-nums">
        <span
          className={cn(
            "inline-flex size-6 items-center justify-center rounded-full",
            !day.inMonth && "text-slate",
            today && "ring-1 ring-clay",
          )}
        >
          {dayNumber(day.date)}
        </span>
      </span>
      {overflow > 0 ? (
        <DayOverflow date={day.date} entries={day.entries} count={overflow} onOpen={onOpen} />
      ) : null}
    </div>
  );
}

function MonthBarFor({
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
  const percentages = useMemo(
    () => ({ left: (left / 7) * 100, right: (right / 7) * 100 }),
    [left, right],
  );
  return <MonthBar bar={bar} left={percentages.left} right={percentages.right} onOpen={onOpen} />;
}

function DayOverflow({
  date,
  entries,
  count,
  onOpen,
}: {
  date: string;
  entries: CalendarBar[];
  count: number;
  onOpen: (bar: CalendarBar) => void;
}) {
  return (
    <Popover>
      <PopoverTrigger
        className={cn(
          buttonClass({ variant: "ghost", size: "sm" }),
          "relative z-20 mt-auto ml-1 min-h-6 w-fit px-1 font-mono text-caption",
        )}
        aria-label={`${count} more entries on ${date}`}
      >
        +{count} more
      </PopoverTrigger>
      <PopoverContent align="start" className="w-[min(20rem,calc(100vw-2rem))]">
        <MonoLabel>{date}</MonoLabel>
        <div className="mt-3 flex flex-col gap-1.5">
          {entries.map((entry) => (
            <EntryPill key={entry.key} bar={entry} onOpen={onOpen} />
          ))}
        </div>
      </PopoverContent>
    </Popover>
  );
}
