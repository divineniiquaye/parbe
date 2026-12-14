import { addDays } from "@superhost/ui";
import type { PublicAvailabilityDay } from "@superhost/validation";

/*
 * The bookable window a property page asks the public API for (api.md §15: `?from&to`, 1..186
 * days). The window starts yesterday in UTC so a property in Accra (UTC+0, no DST) never sees its
 * "today" refused, and it ends 185 days out. A night missing from `unavailable` is free.
 */

export const AVAILABILITY_WINDOW_DAYS = 186;

export function todayDay(now: Date = new Date()): string {
  return now.toISOString().slice(0, 10);
}

export interface AvailabilityWindow {
  min: string;
  max: string;
  unavailable: string[];
}

export function availabilityWindow(today: string): {
  query: { from: string; to: string };
  min: string;
  max: string;
} {
  const from = addDays(today, -1);
  const to = addDays(from, AVAILABILITY_WINDOW_DAYS);
  return { query: { from, to }, min: today, max: addDays(to, -1) };
}

export function unavailableNights(days: PublicAvailabilityDay[]): string[] {
  return days.filter((day) => !day.available).map((day) => day.date);
}

export function nightChecker(unavailable: readonly string[]): (iso: string) => boolean {
  const busy = new Set(unavailable);
  return (iso: string) => busy.has(iso);
}
