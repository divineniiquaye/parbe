"use client";

import { ChevronLeft, ChevronRight } from "lucide-react";
import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { type ClassNames, type DayButtonProps, DayPicker, type DayProps } from "react-day-picker";

import { cn } from "./cn";
import {
  canCheckIn,
  dateToIso,
  type IsoDate,
  isoToDate,
  isUnavailable,
  makeDayBlocked,
  pickRangeDay,
  type RangeDraft,
  type RangeError,
  type RangeRules,
  todayIso,
} from "./date-range";

interface CalendarShared {
  numberOfMonths?: 1 | 2;
  min?: IsoDate;
  max?: IsoDate;
  isDateDisabled?: (iso: IsoDate) => boolean;
  minNights?: number;
  maxNights?: number;
  weekStartsOn?: 0 | 1 | 2 | 3 | 4 | 5 | 6;
  defaultMonth?: IsoDate;
  label?: string;
  footer?: ReactNode;
  className?: string;
}

export type CalendarProps = CalendarShared &
  (
    | {
        mode: "single";
        value: IsoDate | null;
        onChange: (iso: IsoDate) => void;
      }
    | {
        mode: "range";
        value: RangeDraft;
        onChange: (next: RangeDraft) => void;
        onRejected?: (error: RangeError) => void;
      }
  );

const CAPTION = new Intl.DateTimeFormat("en-GB", { month: "long", year: "numeric" });
const WEEKDAY = new Intl.DateTimeFormat("en-GB", { weekday: "short" });

// Dates here are local noon (isoToDate), so the grid formats in the viewer's zone.
const FORMATTERS = {
  formatCaption: (month: Date) => CAPTION.format(month),
  formatWeekdayName: (day: Date) => WEEKDAY.format(day),
};

const CLASS_NAMES: Partial<ClassNames> = {
  root: "relative w-max max-w-full select-none",
  months: "flex flex-col gap-6 sm:flex-row sm:gap-8",
  month: "relative w-max",
  month_caption: "flex h-11 items-center justify-center px-12",
  caption_label: "font-sans text-body font-medium text-ink",
  // The month caption is a full-width block painted after the nav; without a stacking level it
  // swallows clicks on the arrows (keyboard still worked). Keep the nav above it.
  nav: "absolute inset-x-0 top-0 z-10 flex h-11 items-center justify-between",
  button_previous:
    "inline-flex size-11 cursor-pointer items-center justify-center rounded-btn-sm text-ink transition-colors duration-fast hover:bg-mist aria-disabled:cursor-not-allowed aria-disabled:opacity-40 motion-reduce:transition-none",
  button_next:
    "inline-flex size-11 cursor-pointer items-center justify-center rounded-btn-sm text-ink transition-colors duration-fast hover:bg-mist aria-disabled:cursor-not-allowed aria-disabled:opacity-40 motion-reduce:transition-none",
  month_grid: "w-max border-collapse",
  weekday: "h-9 w-11 p-0 text-center font-mono text-caption font-normal uppercase text-slate",
  day: "relative h-11 w-11 p-0 text-center",
};

function CalendarChevron({ orientation }: { orientation?: "up" | "down" | "left" | "right" }) {
  const Icon = orientation === "left" ? ChevronLeft : ChevronRight;
  return <Icon aria-hidden="true" size={18} strokeWidth={1.5} />;
}

function CalendarDayButton(props: DayButtonProps) {
  const buttonRef = useRef<HTMLButtonElement>(null);
  const {
    day: _day,
    modifiers,
    className,
    children,
    disabled: _nativeDisabled,
    "aria-disabled": _ariaDisabled,
    "aria-label": ariaLabel,
    ...rest
  } = props;
  // DayPicker moves its focus target with the arrow keys; the button must take DOM focus to follow.
  const focused = modifiers.focused === true;
  useEffect(() => {
    if (focused) buttonRef.current?.focus();
  }, [focused]);
  const blocked = modifiers.disabled === true;
  const unavailable = modifiers.unavailable === true;
  const checkOutOnly = modifiers.checkOutOnly === true;
  const endpoint = modifiers.endpoint === true;
  const bandLeft = modifiers.bandLeft === true;
  const bandRight = modifiers.bandRight === true;
  const bandPreview = modifiers.bandPreview === true;
  const band = bandLeft || bandRight;
  const bandSide =
    bandLeft && bandRight
      ? "inset-x-0"
      : bandRight
        ? "left-1/2 right-0"
        : bandLeft
          ? "left-0 right-1/2"
          : null;

  return (
    <>
      {band && bandSide ? (
        <span
          aria-hidden="true"
          className={cn(
            "pointer-events-none absolute inset-y-0 border-y",
            bandPreview ? "border-ink/50 bg-sandy/50" : "border-ink bg-sandy",
            bandSide,
          )}
        />
      ) : null}
      <button
        {...rest}
        ref={buttonRef}
        type="button"
        aria-current={modifiers.today ? "date" : undefined}
        aria-disabled={blocked || undefined}
        aria-label={
          ariaLabel && unavailable
            ? `${ariaLabel}, ${checkOutOnly ? "check-out only" : "unavailable"}`
            : ariaLabel
        }
        className={cn(
          "relative inline-flex size-11 cursor-pointer items-center justify-center font-sans text-body-sm font-medium tabular-nums text-ink transition-colors duration-fast ease-out-quart motion-reduce:transition-none",
          endpoint
            ? "rounded-pill bg-ink text-paper hover:bg-umber"
            : band
              ? "rounded-none hover:bg-sand/60"
              : "rounded-pill hover:bg-mist",
          !endpoint && unavailable && "text-slate line-through",
          modifiers.today && "underline decoration-clay decoration-2 underline-offset-[6px]",
          blocked && "cursor-not-allowed text-slate line-through opacity-60 hover:bg-transparent",
          className,
        )}
      >
        {children}
      </button>
    </>
  );
}

function CalendarDay({ day: _day, modifiers, ...cell }: DayProps) {
  return (
    <td {...cell} aria-selected={modifiers.hidden === true ? undefined : cell["aria-selected"]} />
  );
}

const COMPONENTS = { DayButton: CalendarDayButton, Chevron: CalendarChevron, Day: CalendarDay };

const ignoreSelect = (): undefined => undefined;

export function Calendar(props: CalendarProps) {
  const {
    numberOfMonths = 1,
    min,
    max,
    isDateDisabled,
    minNights,
    maxNights,
    weekStartsOn = 1,
    defaultMonth,
    label = "Choose a date",
    footer,
    className,
  } = props;
  const isRange = props.mode === "range";
  const draft: RangeDraft = props.mode === "range" ? props.value : { from: props.value, to: null };
  const from = draft.from;
  const to = draft.to;

  const rules: RangeRules = useMemo(
    () => ({ min, max, isDateDisabled, minNights, maxNights }),
    [min, max, isDateDisabled, minNights, maxNights],
  );
  const [month, setMonth] = useState<Date>(() =>
    isoToDate(defaultMonth ?? from ?? min ?? todayIso()),
  );
  const [hover, setHover] = useState<IsoDate | null>(null);

  const isBlocked = useMemo(
    () =>
      isRange ? makeDayBlocked({ from, to }, rules) : (iso: IsoDate) => !canCheckIn(iso, rules),
    [isRange, from, to, rules],
  );

  // The band runs from `from` to the committed `to`, or while a check-in is pending, to the hovered day.
  const previewEnd =
    isRange && from !== null && to === null && hover !== null && hover > from && !isBlocked(hover)
      ? hover
      : null;
  const bandEnd = to ?? previewEnd;
  const bandPreview = to === null;

  const modifiers = useMemo(
    () => ({
      endpoint: (date: Date) => {
        const iso = dateToIso(date);
        return iso === from || iso === to;
      },
      bandLeft: (date: Date) => {
        const iso = dateToIso(date);
        return from !== null && bandEnd !== null && iso > from && iso <= bandEnd;
      },
      bandRight: (date: Date) => {
        const iso = dateToIso(date);
        return from !== null && bandEnd !== null && iso >= from && iso < bandEnd;
      },
      bandPreview: () => bandPreview,
      unavailable: (date: Date) => isUnavailable(dateToIso(date), rules),
      // The first unavailable night after a pending check-in: a valid check-out, not a stay night.
      checkOutOnly: (date: Date) => {
        const iso = dateToIso(date);
        return (
          isRange && from !== null && to === null && isUnavailable(iso, rules) && !isBlocked(iso)
        );
      },
    }),
    [isRange, from, to, bandEnd, bandPreview, rules, isBlocked],
  );

  const selectedRange = useMemo(
    () =>
      from === null
        ? undefined
        : { from: isoToDate(from), to: to === null ? undefined : isoToDate(to) },
    [from, to],
  );
  const selectedSingle = useMemo(() => (from === null ? undefined : isoToDate(from)), [from]);

  const onDayClick = (date: Date) => {
    const iso = dateToIso(date);
    if (props.mode === "single") {
      props.onChange(iso);
      return;
    }
    const result = pickRangeDay(draft, iso, rules);
    if (result.error) props.onRejected?.(result.error);
    else props.onChange(result.draft);
  };

  const shared = {
    numberOfMonths,
    month,
    onMonthChange: setMonth,
    startMonth: min === undefined ? undefined : isoToDate(min),
    endMonth: max === undefined ? undefined : isoToDate(max),
    weekStartsOn,
    showOutsideDays: false,
    classNames: CLASS_NAMES,
    components: COMPONENTS,
    formatters: FORMATTERS,
    modifiers,
    onSelect: ignoreSelect,
    disabled: (date: Date) => isBlocked(dateToIso(date)),
    onDayClick,
    onDayMouseEnter: (date: Date) => setHover(dateToIso(date)),
    onDayMouseLeave: () => setHover(null),
    onDayFocus: (date: Date) => setHover(dateToIso(date)),
    onDayBlur: () => setHover(null),
  };

  return (
    <div
      role="group"
      aria-label={label}
      className={cn("flex w-max max-w-full flex-col gap-4", className)}
    >
      {isRange ? (
        <DayPicker mode="range" selected={selectedRange} {...shared} />
      ) : (
        <DayPicker mode="single" selected={selectedSingle} {...shared} />
      )}
      {footer}
    </div>
  );
}
