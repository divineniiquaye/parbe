import { z } from "zod";

import type { BookingStatus } from "./bookings.ts";
import type { GuestBookingExperience } from "./experiences.ts";

/* The guest's own profile and bookings as the API returns them (api.md §16). Read types only. */

export const guestProfilePatch = z.strictObject({
  name: z.string().trim().min(1, "Enter your name.").max(120, "Use at most 120 characters."),
});

export type GuestProfileValues = z.infer<typeof guestProfilePatch>;

export interface GuestMe {
  userId: string;
  name: string;
  email: string | null;
  emailVerified: boolean;
  phone: string | null;
  phoneVerified: boolean;
  openRequests: number;
}

export interface GuestPhoto {
  url: string;
  caption: string;
}

export interface GuestBookingProperty {
  slug: string;
  kind: "apartment" | "space";
  title: string;
  coverPhoto: GuestPhoto | null;
  location: {
    neighbourhood: string;
    city: string;
    region: string;
    countryCode: string;
  };
  checkInTime: string;
  checkOutTime: string;
  address: { line1: string; postalCode: string; city: string } | null;
}

export interface GuestBookingPayment {
  status: "not_required" | "awaiting_payment" | "pending" | "paid" | "refunded";
  required: boolean;
  provider: string | null;
}

export interface PaymentStart {
  authorizationUrl: string;
  reference: string;
}

export interface PaymentReceived {
  paid: boolean;
  ref: string;
  reference: string;
}

export interface GuestBooking {
  ref: string;
  status: BookingStatus;
  property: GuestBookingProperty;
  checkIn: string;
  checkOut: string;
  startTime: string | null;
  endTime: string | null;
  sameDay: boolean;
  nights: number;
  guestCount: number;
  guestName: string;
  notes: string;
  totalMinor: number;
  currency: string;
  experiences: GuestBookingExperience[];
  experiencesPending: boolean;
  holdExpiresAt: string | null;
  payment: GuestBookingPayment;
  cancelledBy: "guest" | "staff" | "system" | null;
  cancelReason: string;
  canCancel: boolean;
  createdAt: string;
  confirmedAt: string | null;
  cancelledAt: string | null;
}
