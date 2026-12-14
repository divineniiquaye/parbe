/*
 * Display text for expenses (design-tokens.md §10.2). Dates are calendar days ("YYYY-MM-DD"), so
 * they are formatted in UTC and no timezone shifts a billing period by a day.
 */

export function shortDay(iso: string): string {
  const [year = 1970, month = 1, day = 1] = iso.split("-").map(Number);
  return new Date(Date.UTC(year, month - 1, day)).toLocaleDateString("en-GB", {
    timeZone: "UTC",
    day: "numeric",
    month: "short",
  });
}

export function formatPeriod(period: { start: string; end: string }): string {
  return `${shortDay(period.start)} to ${shortDay(period.end)}`;
}
