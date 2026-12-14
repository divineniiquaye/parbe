import type { PublicExperience } from "@superhost/validation";

import {
  experienceAlt,
  experiencePhoto,
  experiencePriceLine,
  featuredExperiences,
} from "../experiences/index.ts";
import { experiencesPage } from "./content.ts";

/*
 * The /experiences page's data (design-tokens.md §8.3). The page is driven by the storefront's
 * public list (api.md §31.1), not by the static catalogue: `guestServices` stays only for the
 * contact form's prefill, so adding or repricing an experience is an admin change. Nothing here
 * touches the network or a server-only module, so the client carousel can receive plain strings.
 */

export interface ExperienceCardItem {
  id: string;
  title: string;
  summary: string;
  priceLabel: string;
  imageUrl: string | null;
  alt: string;
  href: string;
}

export const EXPERIENCE_ENQUIRY_HREF: string = experiencesPage.plan.cta.href;

export const EXPERIENCE_EMPTY_LABEL = "EXPERIENCES SOON";

export function experienceCards(experiences: readonly PublicExperience[]): ExperienceCardItem[] {
  return featuredExperiences(experiences).map((experience) => ({
    id: experience.id,
    title: experience.title,
    summary: experience.summary,
    priceLabel: experiencePriceLine(experience),
    imageUrl: experiencePhoto(experience),
    alt: experienceAlt(experience),
    href: EXPERIENCE_ENQUIRY_HREF,
  }));
}
