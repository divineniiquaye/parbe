import { z } from "zod";

import { uuid } from "./common.ts";

/*
 * Bookable experiences (api.md §31, data-model.md §11). The website reads the storefront's active
 * list and sends a selection with a booking request; a fixed item joins the total at request time
 * and a dynamic one waits for a staff quote. Only the selection is writable from the website.
 */

export const experiencePricingModeValues = ["fixed", "dynamic"] as const;
export const experiencePricingMode = z.enum(experiencePricingModeValues);
export type ExperiencePricingMode = z.infer<typeof experiencePricingMode>;

export const experienceQuoteStatusValues = ["fixed", "pending", "quoted", "declined"] as const;
export const experienceQuoteStatus = z.enum(experienceQuoteStatusValues);
export type ExperienceQuoteStatus = z.infer<typeof experienceQuoteStatus>;

export const MAX_SELECTED_EXPERIENCES = 8;
export const MAX_EXPERIENCE_NOTE_CHARS = 500;

export const bookingExperienceChoice = z.strictObject({
  experienceId: uuid,
  note: z.string().trim().max(MAX_EXPERIENCE_NOTE_CHARS, "Use at most 500 characters.").optional(),
});

export type BookingExperienceChoice = z.infer<typeof bookingExperienceChoice>;

export const bookingExperiences = z
  .array(bookingExperienceChoice)
  .max(MAX_SELECTED_EXPERIENCES, "Choose at most eight experiences.")
  .refine(
    (items) => new Set(items.map((item) => item.experienceId)).size === items.length,
    "Choose each experience once.",
  );

export type BookingExperiences = z.infer<typeof bookingExperiences>;

export interface PublicExperience {
  id: string;
  title: string;
  summary: string;
  pricingMode: ExperiencePricingMode;
  priceMinor: number | null;
  currency: string;
  imageUrl: string | null;
}

export interface GuestBookingExperience {
  id: string;
  title: string;
  pricingMode: ExperiencePricingMode;
  priceMinor: number | null;
  currency: string;
  note: string | null;
  status: ExperienceQuoteStatus;
}
