"use client";

import { Star } from "lucide-react";
import { type KeyboardEvent, type MouseEvent, useCallback, useId, useRef, useState } from "react";

import { cn } from "./cn";

export type RatingValue = 1 | 2 | 3 | 4 | 5;

const DEFAULT_LABELS = ["Poor", "Fair", "Good", "Very good", "Excellent"] as const;

const OPTIONS: readonly RatingValue[] = [1, 2, 3, 4, 5];

export interface RatingInputProps {
  label: string;
  name?: string;
  value?: RatingValue | null;
  defaultValue?: RatingValue | null;
  onValueChange?: (value: RatingValue) => void;
  labels?: readonly [string, string, string, string, string];
  required?: boolean;
  disabled?: boolean;
  className?: string;
}

function ratingOf(target: EventTarget): RatingValue | null {
  if (!(target instanceof Element)) return null;
  const option = target.closest<HTMLElement>("[data-rating]");
  const parsed = Number(option?.dataset.rating);
  return OPTIONS.find((candidate) => candidate === parsed) ?? null;
}

export function RatingInput({
  label,
  name,
  value,
  defaultValue = null,
  onValueChange,
  labels = DEFAULT_LABELS,
  required = false,
  disabled = false,
  className,
}: RatingInputProps) {
  const [internal, setInternal] = useState<RatingValue | null>(defaultValue);
  const current = value !== undefined ? value : internal;
  const group = useRef<HTMLDivElement>(null);
  const captionId = useId();
  const wordId = useId();
  // The chosen option is the tab stop; with nothing chosen, the first option is.
  const tabStop: RatingValue = current ?? 1;

  const choose = useCallback(
    (next: RatingValue) => {
      if (value === undefined) setInternal(next);
      onValueChange?.(next);
    },
    [value, onValueChange],
  );

  const onClick = useCallback(
    (event: MouseEvent<HTMLDivElement>) => {
      const picked = ratingOf(event.target);
      if (picked !== null) choose(picked);
    },
    [choose],
  );

  const onKeyDown = useCallback(
    (event: KeyboardEvent<HTMLDivElement>) => {
      const focused = ratingOf(event.target);
      if (focused === null) return;
      const last = OPTIONS.length - 1;
      const index = OPTIONS.indexOf(focused);
      let target: number;
      switch (event.key) {
        case "ArrowRight":
        case "ArrowDown":
          target = index === last ? 0 : index + 1;
          break;
        case "ArrowLeft":
        case "ArrowUp":
          target = index === 0 ? last : index - 1;
          break;
        case "Home":
          target = 0;
          break;
        case "End":
          target = last;
          break;
        default:
          return;
      }
      event.preventDefault();
      const next = OPTIONS[target];
      if (next === undefined) return;
      choose(next);
      group.current?.querySelectorAll<HTMLButtonElement>("[data-rating]")[target]?.focus();
    },
    [choose],
  );

  return (
    <div className={cn("flex flex-col gap-2", className)}>
      <span id={captionId} className="font-sans text-body-sm text-ink">
        {label}
      </span>
      <div
        ref={group}
        role="radiogroup"
        // Focusable so the repo's lint accepts the group (jsx-a11y). -1 keeps it out of the tab order.
        tabIndex={-1}
        aria-labelledby={captionId}
        aria-describedby={wordId}
        aria-required={required || undefined}
        aria-disabled={disabled || undefined}
        onClick={onClick}
        onKeyDown={onKeyDown}
        className="flex flex-wrap gap-1"
      >
        {OPTIONS.map((option) => {
          const checked = current === option;
          return (
            <button
              key={option}
              type="button"
              role="radio"
              data-rating={option}
              aria-checked={checked}
              tabIndex={option === tabStop ? 0 : -1}
              disabled={disabled}
              className="inline-flex size-11 shrink-0 cursor-pointer flex-col items-center justify-center gap-0.5 rounded-btn-sm bg-transparent font-mono text-caption text-ink hover:bg-mist focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay disabled:cursor-not-allowed disabled:opacity-50 motion-reduce:transition-none"
            >
              <Star
                aria-hidden="true"
                size={20}
                strokeWidth={1.5}
                fill={checked ? "currentColor" : "none"}
                className={checked ? "text-ink" : "text-taupe"}
              />
              <span>{option}</span>
            </button>
          );
        })}
      </div>
      <p id={wordId} aria-live="polite" className="m-0 min-h-5 font-sans text-body-sm text-ink">
        {current === null ? "" : labels[current - 1]}
      </p>
      {name ? <input type="hidden" name={name} value={current ?? ""} disabled={disabled} /> : null}
    </div>
  );
}
