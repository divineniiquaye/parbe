import { z } from "zod";

import { type PropertyKind, uuid } from "./common.ts";
import type { NotificationStatus } from "./integrations.ts";
import type { PublicPropertyBadge } from "./public.ts";

/*
 * Reviews (api.md §25, data-model.md §10.4, §10.10). The first half is the public review-link
 * surface; the second the staff list, moderation and request schemas. The token travels only in
 * request bodies: no schema, path or query in this file ever puts it in a URL.
 */

export const reviewToken = z
  .string()
  .regex(/^[A-Za-z0-9_-]{43}$/, "This review link is not valid.");

export const reviewLinkStatusValues = ["open", "used", "expired", "reviewed"] as const;
export const reviewLinkStatus = z.enum(reviewLinkStatusValues);
export type ReviewLinkStatus = z.infer<typeof reviewLinkStatus>;

export const reviewLookupInput = z.strictObject({
  token: reviewToken,
});

export type ReviewLookupValues = z.infer<typeof reviewLookupInput>;

export const reviewScore = z.coerce
  .number()
  .int("Choose a rating from 1 to 5.")
  .min(1, "Choose a rating from 1 to 5.")
  .max(5, "Choose a rating from 1 to 5.");

export const reviewRatingsInput = z.strictObject({
  cleanliness: reviewScore,
  accuracy: reviewScore,
  communication: reviewScore,
  location: reviewScore,
  value: reviewScore,
});

export const reviewCategoryKeys = [
  "cleanliness",
  "accuracy",
  "communication",
  "location",
  "value",
] as const;
export type ReviewCategoryKey = (typeof reviewCategoryKeys)[number];

export const reviewSubmitInput = z.strictObject({
  token: reviewToken,
  overall: reviewScore,
  ratings: reviewRatingsInput,
  comment: z.string().max(2000, "Use at most 2000 characters.").default(""),
  displayName: z
    .string()
    .trim()
    .min(1, "Enter the name to show with your review.")
    .max(40, "Use at most 40 characters.")
    .refine(
      (value) => !value.includes("@") && !value.includes("://"),
      "Use a name, without an email address or a link.",
    ),
});

export type ReviewSubmitValues = z.infer<typeof reviewSubmitInput>;

export const reviewCursor = z
  .string()
  .regex(/^[A-Za-z0-9_-]{1,512}$/, "That page of reviews is not valid.");

export const publicReviewQuery = z.strictObject({
  limit: z.coerce.number().int().min(1).max(20).optional(),
  cursor: reviewCursor.optional(),
});

export type PublicReviewQuery = z.infer<typeof publicReviewQuery>;

/* ---- response types ---- */

export interface ReviewLinkPhoto {
  url: string;
  caption: string;
}

export interface ReviewLinkProperty {
  title: string;
  kind: PropertyKind;
  coverPhoto: ReviewLinkPhoto | null;
}

export interface ReviewLinkStay {
  checkIn: string;
  checkOut: string;
  sameDay: boolean;
}

export interface ReviewLookup {
  status: ReviewLinkStatus;
  property: ReviewLinkProperty;
  stay: ReviewLinkStay;
  guestFirstName: string;
  expiresAt: string;
}

export interface ReviewReceived {
  received: boolean;
}

export interface PublicReview {
  displayName: string;
  stayMonth: string;
  overall: number;
  comment: string;
}

export interface PublicReviewPage {
  data: PublicReview[];
  nextCursor: string | null;
}

/* ---- staff surface (api.md §25.1) ---- */

export const reviewStatusValues = ["published", "hidden"] as const;
export const reviewStatus = z.enum(reviewStatusValues);
export type ReviewStatus = z.infer<typeof reviewStatus>;

export const reviewStatusFilterValues = ["published", "hidden", "all"] as const;
export const reviewStatusFilter = z.enum(reviewStatusFilterValues);
export type ReviewStatusFilter = z.infer<typeof reviewStatusFilter>;

export const staffReviewQuery = z.strictObject({
  propertyId: uuid.optional(),
  status: reviewStatusFilter.optional(),
  rating: reviewScore.optional(),
  cursor: reviewCursor.optional(),
  limit: z.coerce
    .number()
    .int("Use a whole number.")
    .min(1, "Ask for at least one review.")
    .max(100, "Ask for at most 100 reviews.")
    .optional(),
});

export type StaffReviewQuery = z.infer<typeof staffReviewQuery>;

export const reviewHideInput = z.strictObject({
  reason: z
    .string()
    .trim()
    .min(3, "Write at least 3 characters.")
    .max(500, "Use at most 500 characters."),
});

export type ReviewHideValues = z.infer<typeof reviewHideInput>;

export const reviewChannelValues = ["email", "sms"] as const;
export const reviewChannel = z.enum(reviewChannelValues);
export type ReviewChannel = z.infer<typeof reviewChannel>;

export const reviewRequestInput = z.strictObject({
  channels: z
    .array(reviewChannel)
    .min(1, "Choose email, text message or both.")
    .max(2, "Choose email, text message or both.")
    .optional(),
});

export type ReviewRequestValues = z.infer<typeof reviewRequestInput>;

export interface ReviewUserRef {
  userId: string;
  name: string;
}

export interface ReviewProperty {
  id: string;
  name: string;
  kind: PropertyKind;
}

export interface ReviewRatings {
  cleanliness: number;
  accuracy: number;
  communication: number;
  location: number;
  value: number;
}

export interface StaffReview {
  id: string;
  reservationId: string;
  bookingRef: string | null;
  property: ReviewProperty;
  guestName: string;
  displayName: string;
  overall: number;
  ratings: ReviewRatings;
  comment: string;
  status: ReviewStatus;
  hiddenReason: string | null;
  hiddenBy: ReviewUserRef | null;
  hiddenAt: string | null;
  stayMonth: string;
  submittedAt: string;
}

export interface ReviewRequest {
  id: string;
  kind: "auto" | "manual";
  requestedBy: ReviewUserRef | null;
  emailStatus: NotificationStatus | null;
  smsStatus: NotificationStatus | null;
  expiresAt: string;
  usedAt: string | null;
  createdAt: string;
}

export interface ReviewContacts {
  email: boolean;
  sms: boolean;
}

export interface ReservationReview {
  review: StaffReview | null;
  requests: ReviewRequest[];
  eligible: boolean;
  contacts: ReviewContacts;
}

export interface ReviewSummary {
  propertyId: string;
  name: string;
  kind: PropertyKind;
  published: boolean;
  count: number;
  average: number | null;
  categories: ReviewRatings | null;
  badge: PublicPropertyBadge | null;
}
