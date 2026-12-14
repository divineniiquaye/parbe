"use client";

import {
  type ChangeEvent,
  type ClipboardEvent,
  type FocusEvent,
  type KeyboardEvent,
  useEffect,
  useRef,
} from "react";

import { cn } from "./cn";

/*
 * Six separate digit boxes (design-tokens.md §6): paste or a phone's `one-time-code` autofill fills
 * them all, `inputmode="numeric"` raises the number pad, and backspace walks back. The value is six
 * characters, one per box, with a space for an empty box; the form rejects anything that is not six
 * digits.
 */

const KEYS = ["first", "second", "third", "fourth", "fifth", "sixth"] as const;
const LENGTH = KEYS.length;

export interface OtpInputProps {
  value: string;
  onChange: (value: string) => void;
  label: string;
  describedBy?: string;
  invalid?: boolean;
  disabled?: boolean;
  autoFocusOnMount?: boolean;
}

export function OtpInput({
  value,
  onChange,
  label,
  describedBy,
  invalid = false,
  disabled = false,
  autoFocusOnMount = false,
}: OtpInputProps) {
  const group = useRef<HTMLDivElement>(null);
  const initial = useRef(value.padEnd(LENGTH, " ").slice(0, LENGTH));
  const digits = value.padEnd(LENGTH, " ").slice(0, LENGTH).split("");

  function focusBox(index: number) {
    const target = Math.max(0, Math.min(LENGTH - 1, index));
    const inputs = group.current?.querySelectorAll("input");
    inputs?.[target]?.focus();
  }

  useEffect(() => {
    if (!autoFocusOnMount) return;
    const filled = initial.current.replace(/ /g, "").length;
    const inputs = group.current?.querySelectorAll("input");
    inputs?.[Math.min(filled, LENGTH - 1)]?.focus();
  }, [autoFocusOnMount, group, initial]);

  function write(from: number, text: string) {
    const typed = text.replace(/\D/g, "");
    if (typed.length === 0) return;
    const next = digits.slice();
    for (let offset = 0; offset < typed.length && from + offset < LENGTH; offset += 1) {
      next[from + offset] = typed.charAt(offset);
    }
    onChange(next.join(""));
    focusBox(from + typed.length);
  }

  function handleChange(index: number, raw: string) {
    const typed = raw.replace(/\D/g, "");
    if (typed.length === 0) return;
    // A box keeps one digit: typing again without selecting replaces it.
    const existing = digits[index] === " " ? "" : (digits[index] ?? "");
    if (typed.length === 2 && existing !== "" && typed.startsWith(existing)) {
      write(index, typed.slice(1));
      return;
    }
    write(index, typed);
  }

  function handleKeyDown(index: number, event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === "Backspace") {
      event.preventDefault();
      const next = digits.slice();
      next[index] = " ";
      onChange(next.join(""));
      focusBox(index - 1);
      return;
    }
    if (event.key === "Delete") {
      event.preventDefault();
      const next = digits.slice();
      next[index] = " ";
      onChange(next.join(""));
      return;
    }
    if (event.key === "ArrowLeft") {
      event.preventDefault();
      focusBox(index - 1);
    }
    if (event.key === "ArrowRight") {
      event.preventDefault();
      focusBox(index + 1);
    }
    if (event.key === "Home") {
      event.preventDefault();
      focusBox(0);
    }
    if (event.key === "End") {
      event.preventDefault();
      focusBox(LENGTH - 1);
    }
  }

  function handlePaste(index: number, event: ClipboardEvent<HTMLInputElement>) {
    event.preventDefault();
    write(index, event.clipboardData.getData("text"));
  }

  const fields = KEYS.map((key, index) => ({
    key,
    index,
    value: digits[index] === " " ? "" : (digits[index] ?? ""),
    onChange: (event: ChangeEvent<HTMLInputElement>) => handleChange(index, event.target.value),
    onKeyDown: (event: KeyboardEvent<HTMLInputElement>) => handleKeyDown(index, event),
    onPaste: (event: ClipboardEvent<HTMLInputElement>) => handlePaste(index, event),
    onFocus: (event: FocusEvent<HTMLInputElement>) => event.target.select(),
  }));

  return (
    <div
      ref={group}
      role="group"
      aria-label={label}
      className="grid w-full grid-cols-6 gap-1 sm:gap-2"
    >
      {fields.map((field) => (
        <input
          key={field.key}
          type="text"
          aria-label={`${label}: digit ${field.index + 1} of ${LENGTH}`}
          aria-describedby={describedBy}
          aria-invalid={invalid || undefined}
          autoComplete={field.index === 0 ? "one-time-code" : "off"}
          inputMode="numeric"
          pattern="[0-9]*"
          maxLength={1}
          disabled={disabled}
          value={field.value}
          onChange={field.onChange}
          onKeyDown={field.onKeyDown}
          onPaste={field.onPaste}
          onFocus={field.onFocus}
          className={cn(
            "h-12 w-full min-w-0 rounded-btn-sm border-[1.5px] border-taupe bg-mist text-center font-mono text-subheading text-ink caret-clay outline-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay disabled:cursor-not-allowed disabled:opacity-50",
            invalid && "border-danger",
          )}
        />
      ))}
    </div>
  );
}
