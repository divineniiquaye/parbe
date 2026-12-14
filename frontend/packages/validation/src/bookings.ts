import { z } from "zod";

import { isoDate, pageQuery, timeOfDay, uuid } from "./common.ts";
import { bookingExperiences } from "./experiences.ts";

/* Guest booking requests (api.md §16, data-model.md §9.4). The API trims text and refuses unknown keys. */

export const bookingScopeValues = ["upcoming", "past", "all"] as const;
export const bookingScope = z.enum(bookingScopeValues);
export type BookingScope = z.infer<typeof bookingScope>;

export const bookingStatusValues = [
  "tentative",
  "confirmed",
  "checked_in",
  "checked_out",
  "cancelled",
  "expired",
] as const;
export const bookingStatus = z.enum(bookingStatusValues);
export type BookingStatus = z.infer<typeof bookingStatus>;

const CONTROL_RE = /\p{Cc}/u;
const E164_RE = /^\+[1-9]\d{7,14}$/;

export const bookingRequestInput = z
  .strictObject({
    propertySlug: z.string().trim().min(1, "Choose a home.").max(80, "Use at most 80 characters."),
    checkIn: isoDate,
    checkOut: isoDate,
    startTime: timeOfDay.optional(),
    endTime: timeOfDay.optional(),
    guestCount: z.number().int().min(1, "At least one guest.").max(50, "At most 50 guests."),
    guestName: z
      .string()
      .trim()
      .min(1, "Enter your name.")
      .max(120, "Use at most 120 characters.")
      .refine((value) => !CONTROL_RE.test(value), "must not contain control characters"),
    contactPhone: z
      .string()
      .trim()
      .regex(E164_RE, "Use an international number such as +233241234567.")
      .optional(),
    notes: z
      .string()
      .trim()
      .max(1000, "Use at most 1000 characters.")
      .refine((value) => !CONTROL_RE.test(value), "must not contain control characters")
      .optional(),
    experiences: bookingExperiences.optional(),
    idempotencyKey: uuid,
  })
  .refine((value) => value.checkOut >= value.checkIn, {
    path: ["checkOut"],
    message: "must not be before checkIn",
  });

export type BookingRequestValues = z.infer<typeof bookingRequestInput>;

export const guestBookingQuery = pageQuery.extend({
  scope: bookingScope.optional(),
});

export const declineBookingInput = z.strictObject({
  reason: z
    .string()
    .trim()
    .min(1, "Give the guest a reason.")
    .max(500, "Use at most 500 characters.")
    .refine((value) => !CONTROL_RE.test(value), "must not contain control characters"),
});

export type DeclineBookingValues = z.infer<typeof declineBookingInput>;
