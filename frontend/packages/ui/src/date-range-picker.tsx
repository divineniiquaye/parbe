"use client";

import { ArrowRight, CalendarDays } from "lucide-react";
import { type MouseEvent, useCallback, useMemo, useState } from "react";

import { Button } from "./button";
import { Calendar } from "./calendar";
import { cn } from "./cn";
import { DateOverlay, useIsWide } from "./date-overlay";
import {
  type DateRangeValue,
  formatDisplayDate,
  formatShortDate,
  type IsoDate,
  nightsBetween,
  type RangeDraft,
  rangeError,
  type RangeError,
  rangeErrorMessage,
  type RangeRules,
} from "./date-range";

export interface DateRangePreset {
  label: string;
  value: DateRangeValue;
}

export interface DateRangePickerProps {
  value: DateRangeValue | null;
  onChange: (value: DateRangeValue | null) => void;
  names?: { from: string; to: string };
  labels?: { from: string; to: string };
  min?: IsoDate;
  max?: IsoDate;
  isDateDisabled?: (iso: IsoDate) => boolean;
  minNights?: number;
  maxNights?: number;
  unit?: "day" | "night";
  numberOfMonths?: 1 | 2;
  presets?: DateRangePreset[];
  label?: string;
  id?: string;
  disabled?: boolean;
  invalid?: boolean;
  className?: string;
}

const DEFAULT_NAMES = { from: "checkIn", to: "checkOut" };
const DEFAULT_LABELS = { from: "Check-in", to: "Check-out" };

const TRIGGER =
  "grid h-11 w-full min-w-0 grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)_auto] items-center gap-2 rounded-btn-sm border-[1.5px] border-taupe bg-mist px-3 text-left font-sans text-ink transition-colors duration-fast ease-out-quart motion-reduce:transition-none aria-invalid:border-danger disabled:cursor-not-allowed disabled:opacity-50";

const PRESET =
  "inline-flex min-h-11 cursor-pointer items-center rounded-pill border-[1.5px] border-taupe px-4 font-sans text-body-sm font-medium text-ink transition-colors duration-fast hover:bg-mist motion-reduce:transition-none";

const EMPTY: RangeDraft = { from: null, to: null };

function draftOf(value: DateRangeValue | null): RangeDraft {
  return value === null ? EMPTY : { from: value.from, to: value.to };
}

function stayWord(count: number, unit: "day" | "night"): string {
  return `${count} ${count === 1 ? unit : `${unit}s`}`;
}

export function DateRangePicker({
  value,
  onChange,
  names = DEFAULT_NAMES,
  labels = DEFAULT_LABELS,
  min,
  max,
  isDateDisabled,
  minNights = 1,
  maxNights,
  unit = "night",
  numberOfMonths,
  presets,
  label = "Dates",
  id,
  disabled,
  invalid,
  className,
}: DateRangePickerProps) {
  const isWide = useIsWide();
  const months = numberOfMonths ?? (isWide ? 2 : 1);
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState<RangeDraft>(() => draftOf(value));
  const [refused, setRefused] = useState<RangeError | null>(null);

  const rules: RangeRules = useMemo(
    () => ({ min, max, isDateDisabled, minNights, maxNights }),
    [min, max, isDateDisabled, minNights, maxNights],
  );

  const stayFrom = draft.from !== null && draft.to !== null ? draft.from : null;
  const stayTo = draft.from !== null && draft.to !== null ? draft.to : null;
  const stayValid =
    stayFrom !== null && stayTo !== null && rangeError(stayFrom, stayTo, rules) === null;
  const nights = stayFrom !== null && stayTo !== null ? nightsBetween(stayFrom, stayTo) : 0;

  const handleOpenChange = useCallback(
    (next: boolean) => {
      if (next) {
        setDraft(draftOf(value));
        setRefused(null);
      }
      setOpen(next);
    },
    [value],
  );

  const handleDraftChange = useCallback((next: RangeDraft) => {
    setDraft(next);
    setRefused(null);
  }, []);

  const apply = useCallback(() => {
    if (stayFrom === null || stayTo === null || !stayValid) return;
    onChange({ from: stayFrom, to: stayTo });
    setOpen(false);
  }, [stayFrom, stayTo, stayValid, onChange]);

  const clear = useCallback(() => {
    setDraft(EMPTY);
    setRefused(null);
    onChange(null);
    setOpen(false);
  }, [onChange]);

  const choosePreset = useCallback(
    (event: MouseEvent<HTMLButtonElement>) => {
      const preset = presets?.[Number(event.currentTarget.dataset.index)];
      if (!preset) return;
      onChange(preset.value);
      setOpen(false);
    },
    [presets, onChange],
  );

  const status = refused
    ? rangeErrorMessage(refused, rules)
    : stayValid
      ? stayWord(nights, unit)
      : draft.from !== null
        ? `Choose ${labels.to.toLowerCase()}`
        : `Choose ${labels.from.toLowerCase()}`;

  const spoken = refused
    ? rangeErrorMessage(refused, rules)
    : stayValid && stayFrom !== null && stayTo !== null
      ? `${labels.from} ${formatShortDate(stayFrom)}, ${labels.to.toLowerCase()} ${formatShortDate(stayTo)}, ${stayWord(nights, unit)}`
      : draft.from !== null
        ? `${labels.from} ${formatShortDate(draft.from)}, choose ${labels.to.toLowerCase()}`
        : "No dates chosen";

  // The trigger is narrow: "Wed 23 Dec" fits, the year lives in the title and the accessible name.
  const fromText = value === null ? null : formatShortDate(value.from);
  const toText = value === null ? null : formatShortDate(value.to);
  const fromFull = value === null ? null : formatDisplayDate(value.from);
  const toFull = value === null ? null : formatDisplayDate(value.to);

  const footer = useMemo(
    () => (
      <div className="sticky bottom-0 z-10 flex flex-wrap items-center justify-between gap-3 border-t border-mortar bg-paper pt-4">
        <p
          aria-hidden="true"
          className={cn("font-mono text-caption uppercase", refused ? "text-danger" : "text-slate")}
        >
          {status}
        </p>
        <div className="flex gap-2">
          <Button variant="ghost" size="sm" onClick={clear}>
            Clear
          </Button>
          <Button size="sm" disabled={!stayValid} onClick={apply}>
            Apply
          </Button>
        </div>
      </div>
    ),
    [refused, status, clear, apply, stayValid],
  );

  const presetButtons = useMemo(
    () =>
      presets?.map((preset, index) => (
        <button
          key={`${preset.value.from}-${preset.value.to}-${preset.label}`}
          type="button"
          data-index={index}
          onClick={choosePreset}
          className={PRESET}
        >
          {preset.label}
        </button>
      )),
    [presets, choosePreset],
  );

  const panel = useMemo(
    () => (
      <div className="flex w-max max-w-full flex-col gap-4">
        {presetButtons && presetButtons.length > 0 ? (
          <div role="group" aria-label="Quick ranges" className="flex flex-wrap gap-2">
            {presetButtons}
          </div>
        ) : null}
        <Calendar
          mode="range"
          label={label}
          value={draft}
          onChange={handleDraftChange}
          onRejected={setRefused}
          numberOfMonths={months}
          min={min}
          max={max}
          isDateDisabled={isDateDisabled}
          minNights={minNights}
          maxNights={maxNights}
          defaultMonth={draft.from ?? undefined}
          footer={footer}
        />
        <p aria-live="polite" className="sr-only">
          {spoken}
        </p>
      </div>
    ),
    [
      presetButtons,
      label,
      draft,
      handleDraftChange,
      months,
      min,
      max,
      isDateDisabled,
      minNights,
      maxNights,
      footer,
      spoken,
    ],
  );

  const triggerProps = useMemo(
    () => ({
      id,
      disabled,
      "aria-invalid": invalid || undefined,
      "aria-label": `${label}: ${labels.from} ${fromFull ?? "not set"}, ${labels.to} ${toFull ?? "not set"}`,
      className: cn(TRIGGER, className),
    }),
    [id, disabled, invalid, label, labels, fromFull, toFull, className],
  );

  const triggerContent = useMemo(
    () => (
      <>
        <span className="min-w-0">
          <span className="block font-mono text-caption uppercase leading-tight text-slate">
            {labels.from}
          </span>
          <span
            title={fromFull ?? undefined}
            className={cn("block truncate text-body-sm", fromText === null && "text-slate")}
          >
            {fromText ?? "Add date"}
          </span>
        </span>
        <ArrowRight aria-hidden="true" size={16} strokeWidth={1.5} className="text-taupe" />
        <span className="min-w-0">
          <span className="block font-mono text-caption uppercase leading-tight text-slate">
            {labels.to}
          </span>
          <span
            title={toFull ?? undefined}
            className={cn("block truncate text-body-sm", toText === null && "text-slate")}
          >
            {toText ?? "Add date"}
          </span>
        </span>
        <CalendarDays aria-hidden="true" size={18} strokeWidth={1.5} className="text-taupe" />
      </>
    ),
    [labels, fromText, toText, fromFull, toFull],
  );

  return (
    <>
      <DateOverlay
        open={open}
        onOpenChange={handleOpenChange}
        title={label}
        triggerProps={triggerProps}
        trigger={triggerContent}
      >
        {panel}
      </DateOverlay>
      <input type="hidden" name={names.from} value={value?.from ?? ""} />
      <input type="hidden" name={names.to} value={value?.to ?? ""} />
    </>
  );
}
