"use client";

import { CalendarDays } from "lucide-react";
import { useCallback, useMemo, useState } from "react";

import { Calendar } from "./calendar";
import { cn } from "./cn";
import { DateOverlay } from "./date-overlay";
import { formatDisplayDate, type IsoDate } from "./date-range";

export interface DatePickerProps {
  value: IsoDate | null;
  onChange: (value: IsoDate) => void;
  name?: string;
  label: string;
  min?: IsoDate;
  max?: IsoDate;
  isDateDisabled?: (iso: IsoDate) => boolean;
  placeholder?: string;
  id?: string;
  disabled?: boolean;
  invalid?: boolean;
  className?: string;
}

const TRIGGER =
  "inline-flex h-11 w-full min-w-0 cursor-pointer items-center gap-2 rounded-btn-sm border-[1.5px] border-taupe bg-mist px-3 text-left font-sans text-body text-ink transition-colors duration-fast ease-out-quart motion-reduce:transition-none aria-invalid:border-danger disabled:cursor-not-allowed disabled:opacity-50";

export function DatePicker({
  value,
  onChange,
  name,
  label,
  min,
  max,
  isDateDisabled,
  placeholder = "Select date",
  id,
  disabled,
  invalid,
  className,
}: DatePickerProps) {
  const [open, setOpen] = useState(false);
  const text = value === null ? placeholder : formatDisplayDate(value);

  const handlePick = useCallback(
    (iso: IsoDate) => {
      onChange(iso);
      setOpen(false);
    },
    [onChange],
  );

  const triggerProps = useMemo(
    () => ({
      id,
      disabled,
      "aria-invalid": invalid || undefined,
      "aria-label": `${label}: ${value === null ? "no date chosen" : text}`,
      className: cn(TRIGGER, className),
    }),
    [id, disabled, invalid, label, value, text, className],
  );

  const triggerContent = useMemo(
    () => (
      <>
        <CalendarDays
          aria-hidden="true"
          size={18}
          strokeWidth={1.5}
          className="shrink-0 text-taupe"
        />
        <span className={cn("min-w-0 flex-1 truncate", value === null && "text-slate")}>
          {text}
        </span>
      </>
    ),
    [value, text],
  );

  return (
    <>
      <DateOverlay
        open={open}
        onOpenChange={setOpen}
        title={label}
        triggerProps={triggerProps}
        trigger={triggerContent}
      >
        <Calendar
          mode="single"
          label={label}
          value={value}
          onChange={handlePick}
          min={min}
          max={max}
          isDateDisabled={isDateDisabled}
          defaultMonth={value ?? undefined}
        />
      </DateOverlay>
      {name ? <input type="hidden" name={name} value={value ?? ""} /> : null}
    </>
  );
}
