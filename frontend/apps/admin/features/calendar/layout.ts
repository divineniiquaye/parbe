/*
 * Calendar layout rules (design-tokens.md §7.2, EB-12). Pure date and geometry helpers, no React and
 * no app imports, so `node --test` can exercise them directly. Every date is a calendar day
 * ("YYYY-MM-DD") with no time zone.
 *
 * Bars follow the contract: they start at the check-in day's midpoint and end at the check-out day's
 * midpoint, so a turnover day shows the leaving stay on the left half and the arriving stay on the
 * right half.
 */

const DAY_MS = 86_400_000;
const WEEKDAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] as const;

export interface CalendarEntry {
  type: "reservation" | "block";
  id: string;
  listingId: string;
  channel: string;
  source: string;
  status: string | null;
  label: string;
  start: string;
  end: string;
  bookingRef: string | null;
  holdExpiresAt: string | null;
}

export interface CalendarBar extends CalendarEntry {
  key: string;
  propertyId: string;
  nights: number;
}

export type BarStyle = "confirmed" | "request" | "tentative" | "checked_out" | "block";

export interface BarPlacement {
  left: number;
  right: number;
}

export interface RangeSelection {
  from: string;
  to: string;
}

export interface MonthDay {
  date: string;
  inMonth: boolean;
  weekend: boolean;
  state: "free" | "booked" | "blocked";
  entries: CalendarBar[];
}

export interface MonthWeek {
  weekStart: string;
  days: MonthDay[];
  bars: { bar: CalendarBar; left: number; right: number }[];
}

export interface AgendaDay {
  date: string;
  entries: CalendarBar[];
}

/* ---- dates ---- */

function parseIso(iso: string): number {
  const [year, month, day] = iso.split("-").map(Number);
  return Date.UTC(year ?? 1970, (month ?? 1) - 1, day ?? 1);
}

export function addDays(iso: string, days: number): string {
  return new Date(parseIso(iso) + days * DAY_MS).toISOString().slice(0, 10);
}

export function daysBetween(from: string, to: string): number {
  return Math.round((parseIso(to) - parseIso(from)) / DAY_MS);
}

export function windowDates(from: string, to: string): string[] {
  const dates: string[] = [];
  for (let date = from; date < to; date = addDays(date, 1)) dates.push(date);
  return dates;
}

function weekday(iso: string): number {
  return new Date(parseIso(iso)).getUTCDay();
}

export function isWeekend(iso: string): boolean {
  const day = weekday(iso);
  return day === 0 || day === 6;
}

export function weekdayName(iso: string): string {
  return WEEKDAYS[(weekday(iso) + 6) % 7] ?? "Mon";
}

export function dayNumber(iso: string): string {
  return String(Number(iso.slice(8, 10)));
}

export function monthTitle(iso: string): string {
  return new Date(parseIso(iso)).toLocaleDateString("en-US", {
    timeZone: "UTC",
    month: "long",
    year: "numeric",
  });
}

export function monthShort(iso: string): string {
  return new Date(parseIso(iso)).toLocaleDateString("en-US", {
    timeZone: "UTC",
    month: "short",
  });
}

export function monthStart(iso: string): string {
  return `${iso.slice(0, 7)}-01`;
}

export function shiftMonth(iso: string, delta: number): string {
  const date = new Date(parseIso(monthStart(iso)));
  date.setUTCMonth(date.getUTCMonth() + delta);
  return date.toISOString().slice(0, 10);
}

export function gridStartFor(monthIso: string): string {
  const first = monthStart(monthIso);
  return addDays(first, -((weekday(first) + 6) % 7));
}

export function monthGroups(dates: string[]): { label: string; start: number; span: number }[] {
  const groups: { label: string; start: number; span: number }[] = [];
  dates.forEach((date, index) => {
    const label = monthTitle(date);
    const last = groups[groups.length - 1];
    if (last && last.label === label) last.span += 1;
    else groups.push({ label, start: index, span: 1 });
  });
  return groups;
}

/* ---- bars ---- */

export function toBars(entries: CalendarEntry[], propertyId: string): CalendarBar[] {
  return entries
    .map((entry) => toBar(entry, propertyId))
    .toSorted((a, b) => a.start.localeCompare(b.start) || a.label.localeCompare(b.label));
}

export function barStyleOf(bar: CalendarEntry): BarStyle {
  if (bar.type === "block") return "block";
  if (bar.status === "tentative") return bar.source === "website" ? "request" : "tentative";
  if (bar.status === "checked_out") return "checked_out";
  return "confirmed";
}

export function barPlacement(bar: CalendarEntry, from: string, to: string): BarPlacement {
  const total = daysBetween(from, to);
  if (total <= 0) return { left: 0, right: 0 };
  const left = clamp(daysBetween(from, bar.start) + 0.5, 0, total);
  const right = clamp(daysBetween(from, bar.end) + 0.5, 0, total);
  return { left: (left / total) * 100, right: (right / total) * 100 };
}

function clamp(value: number, low: number, high: number): number {
  return Math.min(Math.max(value, low), high);
}

export function turnoverDates(entries: CalendarEntry[]): string[] {
  const arrivals = new Set(entries.filter((e) => e.type === "reservation").map((e) => e.start));
  const departures = new Set(entries.filter((e) => e.type === "reservation").map((e) => e.end));
  return [...departures].filter((date) => arrivals.has(date)).toSorted();
}

export function nightStates(
  entries: CalendarEntry[],
  from: string,
  to: string,
): Map<string, "free" | "booked" | "blocked"> {
  const states = new Map<string, "free" | "booked" | "blocked">();
  for (const date of windowDates(from, to)) {
    const booked = entries.some(
      (entry) => entry.type === "reservation" && entry.start <= date && date < entry.end,
    );
    const blocked = entries.some(
      (entry) => entry.type === "block" && entry.start <= date && date < entry.end,
    );
    states.set(date, booked ? "booked" : blocked ? "blocked" : "free");
  }
  return states;
}

export function entriesOn<T extends CalendarEntry>(entries: T[], date: string): T[] {
  return entries
    .filter((entry) => entry.start <= date && date < entry.end)
    .toSorted((a, b) => a.start.localeCompare(b.start) || a.label.localeCompare(b.label));
}

export function entryCovering<T extends CalendarEntry>(entries: T[], date: string): T | null {
  return entriesOn(entries, date)[0] ?? null;
}

/* ---- range selection ---- */

export function pickRange(
  anchor: string | null,
  date: string,
): { anchor: string | null; range: RangeSelection | null } {
  if (anchor === null) return { anchor: date, range: null };
  const first = anchor <= date ? anchor : date;
  const last = anchor <= date ? date : anchor;
  return { anchor: null, range: { from: first, to: addDays(last, 1) } };
}

export function rangeIsFree(from: string, to: string, isFree: (date: string) => boolean): boolean {
  const dates = windowDates(from, to);
  return dates.length > 0 && dates.every(isFree);
}

export function filterBySource<T extends { source: string }>(entries: T[], sources: string[]): T[] {
  if (sources.length === 0) return entries;
  return entries.filter((entry) => sources.includes(entry.source));
}

/* ---- month ---- */

export function monthWeeks(
  monthIso: string,
  entries: CalendarEntry[],
  propertyId: string,
): MonthWeek[] {
  const start = gridStartFor(monthIso);
  const prefix = monthStart(monthIso).slice(0, 7);
  const weeks: MonthWeek[] = [];
  for (let week = 0; week < 6; week += 1) {
    const weekStart = addDays(start, week * 7);
    const weekEnd = addDays(weekStart, 7);
    const days: MonthDay[] = windowDates(weekStart, weekEnd).map((date) => ({
      date,
      inMonth: date.startsWith(prefix),
      weekend: isWeekend(date),
      state: nightStateAt(entries, date),
      entries: entriesOn(entries, date).map((entry) => toBar(entry, propertyId)),
    }));
    weeks.push({ weekStart, days, bars: weekBars(entries, weekStart, weekEnd, propertyId) });
  }
  return weeks;
}

function nightStateAt(entries: CalendarEntry[], date: string): "free" | "booked" | "blocked" {
  const on = entriesOn(entries, date);
  if (on.some((entry) => entry.type === "reservation")) return "booked";
  if (on.length > 0) return "blocked";
  return "free";
}

function weekBars(
  entries: CalendarEntry[],
  weekStart: string,
  weekEnd: string,
  propertyId: string,
) {
  const bars: { bar: CalendarBar; left: number; right: number }[] = [];
  for (const entry of entries) {
    // A check-out day belongs to the week it falls in, so the bar reaches into it.
    if (!(entry.start < weekEnd && entry.end > weekStart)) continue;
    const placement = barPlacement(entry, weekStart, weekEnd);
    bars.push({
      bar: toBar(entry, propertyId),
      left: (placement.left / 100) * 7,
      right: (placement.right / 100) * 7,
    });
  }
  return bars.toSorted((a, b) => a.bar.start.localeCompare(b.bar.start));
}

export function toBar(entry: CalendarEntry, propertyId: string): CalendarBar {
  return {
    ...entry,
    key: `${entry.type}-${entry.id}`,
    propertyId,
    nights: daysBetween(entry.start, entry.end),
  };
}

export function agendaDays(
  monthIso: string,
  entries: CalendarEntry[],
  propertyId: string,
): AgendaDay[] {
  const prefix = monthStart(monthIso).slice(0, 7);
  const days: AgendaDay[] = [];
  let date = monthStart(monthIso);
  while (date.startsWith(prefix)) {
    const on = entriesOn(entries, date);
    if (on.length > 0) days.push({ date, entries: on.map((entry) => toBar(entry, propertyId)) });
    date = addDays(date, 1);
  }
  return days;
}

/* ---- URL ---- */

export interface CalendarLocation {
  view: "timeline" | "month" | null;
  from: string;
  to: string;
  month: string;
  propertyIds: string[];
  sources: string[];
}

export function calendarHref(location: CalendarLocation): string {
  const params = new URLSearchParams();
  if (location.view) params.set("view", location.view);
  if (location.from) params.set("from", location.from);
  if (location.to) params.set("to", location.to);
  if (location.month) params.set("month", monthStart(location.month));
  for (const id of location.propertyIds) params.append("property", id);
  for (const source of location.sources) params.append("source", source);
  return `/calendar?${params.toString()}`;
}
