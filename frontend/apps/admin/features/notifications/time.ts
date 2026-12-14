/*
 * Times on the feed, read on the Ghana clock. Ghana keeps GMT all year, so the clock is UTC and the
 * arithmetic below needs no time-zone library: the server and the browser print the same words.
 */

const MINUTE_MS = 60_000;
const HOUR_MS = 60 * MINUTE_MS;
const DAY_MS = 24 * HOUR_MS;
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

function dayNumber(time: number): number {
  return Math.floor(time / DAY_MS);
}

function dayAndMonth(date: Date): string {
  return `${date.getUTCDate()} ${MONTHS[date.getUTCMonth()]}`;
}

export function relativeTime(iso: string, now: Date): string {
  const then = new Date(iso);
  const age = now.getTime() - then.getTime();
  if (age < MINUTE_MS) return "Just now";
  if (age < HOUR_MS) return `${Math.floor(age / MINUTE_MS)} min ago`;

  const days = dayNumber(now.getTime()) - dayNumber(then.getTime());
  if (days === 0) return `${Math.floor(age / HOUR_MS)} h ago`;
  if (days === 1) return "Yesterday";

  const year = then.getUTCFullYear() === now.getUTCFullYear() ? "" : ` ${then.getUTCFullYear()}`;
  return `${dayAndMonth(then)}${year}`;
}

export function absoluteTime(iso: string): string {
  const then = new Date(iso);
  const hours = String(then.getUTCHours()).padStart(2, "0");
  const minutes = String(then.getUTCMinutes()).padStart(2, "0");
  return `${dayAndMonth(then)}, ${hours}:${minutes}`;
}
