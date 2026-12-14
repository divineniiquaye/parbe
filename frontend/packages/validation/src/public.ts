import { z } from "zod";

import { isoDate, propertyKind, type PropertyKind, type SpaceType } from "./common.ts";

/*
 * Public website API (api.md §15). Mirrors the query strings the website sends and the shapes the
 * API returns; nothing here is editable by a guest, so there is no request body.
 */

export const publicStayQuery = z.strictObject({
  checkIn: isoDate.optional(),
  checkOut: isoDate.optional(),
  guests: z.coerce.number().int().min(1).max(50).optional(),
  kind: propertyKind.optional(),
});

export const publicAvailabilityQuery = z.strictObject({
  from: isoDate,
  to: isoDate,
});

export const publicQuoteQuery = z.strictObject({
  checkIn: isoDate,
  checkOut: isoDate,
  guests: z.coerce.number().int().min(1).max(50).optional(),
});

/* ---- response types ---- */

export interface PublicLocation {
  neighbourhood: string;
  city: string;
  region: string;
  countryCode: string | null;
}

export interface PublicPhoto {
  url: string;
  caption: string;
}

export interface PublicRating {
  average: number;
  count: number;
}

export interface PublicRatingCategories {
  cleanliness: number;
  accuracy: number;
  communication: number;
  location: number;
  value: number;
}

export interface PublicPropertyRating extends PublicRating {
  categories: PublicRatingCategories;
}

export const publicPropertyBadgeValues = [
  "guest_choice",
  "second_favourite",
  "third_favourite",
] as const;
export const publicPropertyBadge = z.enum(publicPropertyBadgeValues);
export type PublicPropertyBadge = z.infer<typeof publicPropertyBadge>;

export interface PublicPropertySummary {
  slug: string;
  kind: PropertyKind;
  spaceType: SpaceType | null;
  title: string;
  summary: string;
  location: PublicLocation;
  bedrooms: number;
  bathrooms: number;
  maxGuests: number;
  nightlyPriceMinor: number;
  currency: string;
  coverPhoto: PublicPhoto | null;
  rating: PublicRating | null;
  badge: PublicPropertyBadge | null;
}

export interface PublicProperty {
  slug: string;
  kind: PropertyKind;
  spaceType: SpaceType | null;
  title: string;
  summary: string;
  description: string;
  location: PublicLocation;
  bedrooms: number;
  bathrooms: number;
  halfBathrooms: number;
  maxGuests: number;
  checkInTime: string;
  checkOutTime: string;
  amenities: string[];
  houseRules: string;
  minNights: number;
  maxNights: number;
  nightlyPriceMinor: number;
  currency: string;
  photos: PublicPhoto[];
  rating: PublicPropertyRating | null;
  badge: PublicPropertyBadge | null;
}

export interface PublicAvailabilityDay {
  date: string;
  available: boolean;
}

export interface PublicAvailability {
  from: string;
  to: string;
  days: PublicAvailabilityDay[];
}

export type QuoteProblem = "stay_length" | "too_many_guests" | "date_out_of_range" | "unavailable";

export interface QuoteLineItem {
  kind: "nights";
  label: string;
  amountMinor: number;
}

export interface QuotePayment {
  required: boolean;
  provider: string | null;
}

export interface Quote {
  available: boolean;
  checkIn: string;
  checkOut: string;
  nights: number;
  guests: number;
  nightlyPriceMinor: number;
  currency: string;
  lineItems: QuoteLineItem[];
  totalMinor: number;
  payment: QuotePayment;
  problems: QuoteProblem[];
}

export interface PublicCapabilities {
  emailCodes: boolean;
  smsCodes: boolean;
  bookings: boolean;
}

export type PublicStayQuery = z.infer<typeof publicStayQuery>;
export type PublicAvailabilityQuery = z.infer<typeof publicAvailabilityQuery>;
export type PublicQuoteQuery = z.infer<typeof publicQuoteQuery>;
