/*
 * Pure date and stay rules for the calendar and the date pickers. No React here, so the rules can be
 * unit-tested with `node --test`. Dates cross the component boundary as ISO calendar days
 * ("YYYY-MM-DD"), which carry no time zone (design-tokens.md §5.2).
 *
 * Night model: a stay from `from` to `to` (check-out) occupies the nights `from`, `from + 1` … `to - 1`.
 * A night marked unavailable cannot be stayed, but a check-out may fall on it, so a stay may end on the
 * first unavailable night and no later.
 */

export type IsoDate = string;

export interface DateRangeValue {
  from: IsoDate;
  to: IsoDate;
}

export interface RangeDraft {
  from: IsoDate | null;
  to: IsoDate | null;
}

export interface RangeRules {
  min?: IsoDate;
  max?: IsoDate;
  isDateDisabled?: (iso: IsoDate) => boolean;
  minNights?: number;
  maxNights?: number;
}

export type RangeError = "out-of-bounds" | "unavailable" | "too-short" | "too-long";

export interface PickResult {
  draft: RangeDraft;
  error: RangeError | null;
}

const DAY_MS = 86_400_000;
const ISO_PATTERN = /^(\d{4})-(\d{2})-(\d{2})$/;
const SEARCH_DAYS = 730;

function utcMs(iso: IsoDate): number {
  const [year = 0, month = 1, day = 1] = iso.split("-").map(Number);
  return Date.UTC(year, month - 1, day);
}

function isoFromUtcMs(ms: number): IsoDate {
  return new Date(ms).toISOString().slice(0, 10);
}

export function isIsoDate(value: unknown): value is IsoDate {
  if (typeof value !== "string") return false;
  const match = ISO_PATTERN.exec(value);
  if (!match) return false;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  const probe = new Date(Date.UTC(year, month - 1, day));
  return (
    probe.getUTCFullYear() === year &&
    probe.getUTCMonth() === month - 1 &&
    probe.getUTCDate() === day
  );
}

export function isoToDate(iso: IsoDate): Date {
  const [year = 0, month = 1, day = 1] = iso.split("-").map(Number);
  return new Date(year, month - 1, day, 12);
}

export function dateToIso(date: Date): IsoDate {
  const year = String(date.getFullYear()).padStart(4, "0");
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

export function todayIso(now: Date = new Date()): IsoDate {
  return dateToIso(now);
}

export function addDays(iso: IsoDate, days: number): IsoDate {
  return isoFromUtcMs(utcMs(iso) + days * DAY_MS);
}

export function nightsBetween(from: IsoDate, to: IsoDate): number {
  return Math.round((utcMs(to) - utcMs(from)) / DAY_MS);
}

export function inBounds(iso: IsoDate, rules: RangeRules): boolean {
  return (
    (rules.min === undefined || iso >= rules.min) && (rules.max === undefined || iso <= rules.max)
  );
}

export function isUnavailable(iso: IsoDate, rules: RangeRules): boolean {
  return rules.isDateDisabled?.(iso) ?? false;
}

export function canCheckIn(iso: IsoDate, rules: RangeRules): boolean {
  return inBounds(iso, rules) && !isUnavailable(iso, rules);
}

export function firstUnavailableNight(from: IsoDate, rules: RangeRules): IsoDate | null {
  if (!rules.isDateDisabled) return null;
  const limit = rules.max ?? addDays(from, SEARCH_DAYS);
  for (let iso = from; iso <= limit; iso = addDays(iso, 1)) {
    if (rules.isDateDisabled(iso)) return iso;
  }
  return null;
}

export function rangeError(from: IsoDate, to: IsoDate, rules: RangeRules): RangeError | null {
  if (!inBounds(from, rules) || !inBounds(to, rules)) return "out-of-bounds";
  const nights = nightsBetween(from, to);
  if (nights < 1) return "too-short";
  for (let iso = from; iso < to; iso = addDays(iso, 1)) {
    if (isUnavailable(iso, rules)) return "unavailable";
  }
  if (nights < (rules.minNights ?? 1)) return "too-short";
  if (rules.maxNights !== undefined && nights > rules.maxNights) return "too-long";
  return null;
}

export function pickRangeDay(draft: RangeDraft, iso: IsoDate, rules: RangeRules): PickResult {
  if (draft.from === null || draft.to !== null || iso <= draft.from) {
    if (!canCheckIn(iso, rules)) {
      return { draft, error: inBounds(iso, rules) ? "unavailable" : "out-of-bounds" };
    }
    return { draft: { from: iso, to: null }, error: null };
  }
  const error = rangeError(draft.from, iso, rules);
  if (error) return { draft, error };
  return { draft: { from: draft.from, to: iso }, error: null };
}

export function makeDayBlocked(draft: RangeDraft, rules: RangeRules): (iso: IsoDate) => boolean {
  const pendingFrom = draft.from !== null && draft.to === null ? draft.from : null;
  const lastCheckOut = pendingFrom === null ? null : firstUnavailableNight(pendingFrom, rules);
  return (iso) => {
    if (!inBounds(iso, rules)) return true;
    if (pendingFrom === null || iso <= pendingFrom) return !canCheckIn(iso, rules);
    if (lastCheckOut !== null && iso > lastCheckOut) return true;
    return rules.maxNights !== undefined && nightsBetween(pendingFrom, iso) > rules.maxNights;
  };
}

export function rangeErrorMessage(error: RangeError, rules: RangeRules): string {
  switch (error) {
    case "out-of-bounds":
      return "Outside the bookable dates";
    case "unavailable":
      return "Includes an unavailable night";
    case "too-short":
      return `Minimum ${rules.minNights ?? 1} ${(rules.minNights ?? 1) === 1 ? "night" : "nights"}`;
    case "too-long":
      return `Maximum ${rules.maxNights} nights`;
  }
}

const DISPLAY = new Intl.DateTimeFormat("en-GB", {
  weekday: "short",
  day: "numeric",
  month: "short",
  year: "numeric",
  timeZone: "UTC",
});

const SHORT = new Intl.DateTimeFormat("en-GB", {
  weekday: "short",
  day: "numeric",
  month: "short",
  timeZone: "UTC",
});

function withoutWeekdayComma(text: string): string {
  return text.replace(/^([A-Za-z]+),\s/, "$1 ");
}

export function formatDisplayDate(iso: IsoDate): string {
  return withoutWeekdayComma(DISPLAY.format(new Date(utcMs(iso))));
}

export function formatShortDate(iso: IsoDate): string {
  return withoutWeekdayComma(SHORT.format(new Date(utcMs(iso))));
}
