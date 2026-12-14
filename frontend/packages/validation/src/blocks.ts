import { z } from "zod";

import { isoDate, text, uuid } from "./common.ts";
import type { CalendarSource, Channel } from "./common.ts";

/* Manual blocks (api.md §7). Half-open [startsOn, endsOn). */

export const blockInput = z
  .strictObject({
    listingId: uuid,
    startsOn: isoDate,
    endsOn: isoDate,
    reason: text(0, 200).optional(),
  })
  .refine((value) => value.endsOn > value.startsOn, {
    path: ["endsOn"],
    message: "endsOn must be after startsOn",
  });

export interface Block {
  id: string;
  propertyId: string;
  listingId: string;
  source: CalendarSource;
  externalUid: string | null;
  startsOn: string;
  endsOn: string;
  reason: string;
  createdAt: string;
}

export interface AvailabilityEntry {
  type: "reservation" | "block";
  id: string;
  listingId: string;
  channel: Channel;
  source: CalendarSource;
  status: string | null;
  label: string;
  start: string;
  end: string;
}

export interface AvailabilityDay {
  date: string;
  state: "free" | "booked" | "blocked";
  checkIn: boolean;
  checkOut: boolean;
}

export interface Availability {
  propertyId: string;
  from: string;
  to: string;
  entries: AvailabilityEntry[];
  days: AvailabilityDay[];
}

export type BlockInput = z.infer<typeof blockInput>;
