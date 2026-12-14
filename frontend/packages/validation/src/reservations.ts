import { z } from "zod";

import { currency, email, isoDate, minorAmount, text, uuid } from "./common.ts";
import type { CalendarSource, Channel, ReservationStatus } from "./common.ts";
import type { GuestRestrictionKind } from "./guests.ts";

/* Reservations (api.md §6). Dates are half-open [checkIn, checkOut). */

const reservationFields = {
  guestName: text(1, 120),
  guestEmail: email.nullable().optional(),
  guestPhone: text(0, 40).nullable().optional(),
  guestCount: z.number().int().min(1).max(50).optional(),
  checkIn: isoDate,
  checkOut: isoDate,
  status: z.enum(["tentative", "confirmed"]).optional(),
  totalMinor: minorAmount().nullable().optional(),
  currency: currency.nullable().optional(),
  notes: text(0, 4000).optional(),
};

function checkOutAfterCheckIn(value: { checkIn?: string; checkOut?: string }): boolean {
  if (value.checkIn === undefined || value.checkOut === undefined) return true;
  return value.checkOut > value.checkIn;
}

const CHECK_OUT_MESSAGE = "checkOut must be after checkIn";

export const reservationInput = z
  .strictObject({
    listingId: uuid,
    ...reservationFields,
  })
  .refine((value) => value.checkOut > value.checkIn, {
    path: ["checkOut"],
    message: CHECK_OUT_MESSAGE,
  });

export const reservationPatch = z
  .strictObject({
    ...reservationFields,
  })
  .partial()
  .refine(checkOutAfterCheckIn, { path: ["checkOut"], message: CHECK_OUT_MESSAGE });

/* ---- response types ---- */

export const cancelActorValues = ["guest", "staff", "system"] as const;
export const cancelActor = z.enum(cancelActorValues);
export type CancelActor = z.infer<typeof cancelActor>;

export const paymentStatusValues = [
  "not_required",
  "awaiting_payment",
  "pending",
  "paid",
  "refunded",
] as const;
export const paymentStatus = z.enum(paymentStatusValues);
export type PaymentStatus = z.infer<typeof paymentStatus>;

export interface Reservation {
  id: string;
  propertyId: string;
  propertyName: string;
  listingId: string;
  channel: Channel;
  source: CalendarSource;
  externalUid: string | null;
  bookingRef: string | null;
  guestUserId: string | null;
  holdExpiresAt: string | null;
  holdExpired: boolean;
  paymentStatus: PaymentStatus;
  guestRestriction: GuestRestrictionKind | null;
  refundedMinor: number;
  cancelledBy: CancelActor | null;
  cancelReason: string;
  confirmedAt: string | null;
  status: ReservationStatus;
  guestName: string;
  guestEmail: string | null;
  guestPhone: string | null;
  guestCount: number;
  checkIn: string;
  checkOut: string;
  startTime: string | null;
  endTime: string | null;
  sameDay: boolean;
  nights: number;
  totalMinor: number | null;
  currency: string | null;
  notes: string;
  checkedInAt: string | null;
  checkedOutAt: string | null;
  cancelledAt: string | null;
  cleaningTaskId: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface ReservationSummary {
  id: string;
  propertyId: string;
  propertyName: string;
  channel: Channel;
  guestName: string;
  guestCount: number;
  checkIn: string;
  checkOut: string;
  status: ReservationStatus;
  guestRestriction: GuestRestrictionKind | null;
}

export interface PendingRequest {
  id: string;
  propertyId: string;
  propertyName: string;
  guestName: string;
  guestCount: number;
  checkIn: string;
  checkOut: string;
  bookingRef: string;
  holdExpiresAt: string;
  guestRestriction: GuestRestrictionKind | null;
}

export type ReservationInput = z.infer<typeof reservationInput>;
export type ReservationPatch = z.infer<typeof reservationPatch>;
