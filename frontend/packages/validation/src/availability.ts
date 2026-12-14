import { z } from "zod";

import type { AvailabilityEntry } from "./blocks.ts";
import { isoDate, uuid } from "./common.ts";

/*
 * Calendar timeline (api.md §17.2, EB-12): every requested property over [from, to), with the same
 * entry shape as §8 plus the website request fields. `propertyId` repeats; absent means every
 * non-archived property, and the window is 1..93 days.
 */

export const TIMELINE_MAX_DAYS = 93;
export const TIMELINE_DEFAULT_DAYS = 14;

export const calendarViewValues = ["timeline", "month"] as const;
export const calendarView = z.enum(calendarViewValues);
export type CalendarView = z.infer<typeof calendarView>;

export const timelineQuery = z
  .strictObject({
    from: isoDate,
    to: isoDate,
    propertyId: z.array(uuid).optional(),
  })
  .refine((value) => {
    const days = nightsBetween(value.from, value.to);
    return days >= 1 && days <= TIMELINE_MAX_DAYS;
  }, "the window must be 1-93 days");

export interface TimelineEntry extends AvailabilityEntry {
  bookingRef: string | null;
  holdExpiresAt: string | null;
}

export interface TimelineProperty {
  id: string;
  name: string;
  published: boolean;
  entries: TimelineEntry[];
}

export interface Timeline {
  from: string;
  to: string;
  properties: TimelineProperty[];
}

export type TimelineQuery = z.infer<typeof timelineQuery>;

export function nightsBetween(from: string, to: string): number {
  return Math.round((Date.parse(`${to}T00:00:00Z`) - Date.parse(`${from}T00:00:00Z`)) / 86_400_000);
}
