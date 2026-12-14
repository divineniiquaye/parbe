import { z } from "zod";

import type { ListingStatus } from "./common.ts";
import { text } from "./common.ts";

/*
 * Property website settings (api.md §17.3). `PUT` replaces the whole configuration, so every key
 * is required; `slug: null` clears the web address.
 */

const slugPattern = /^[a-z0-9]+(-[a-z0-9]+)*$/;

export const websiteSlug = text(3, 80).regex(
  slugPattern,
  "must be lowercase words separated by single hyphens",
);

export const websiteInput = z.strictObject({
  slug: websiteSlug.nullable(),
  published: z.boolean(),
  title: text(0, 120),
  summary: text(0, 280),
  description: text(0, 5000),
  neighbourhood: text(0, 80),
  minNights: z.number().int().min(1).max(30),
  maxNights: z.number().int().min(1).max(90),
});

export type PublishProblem =
  | "no_direct_listing"
  | "zero_price"
  | "no_public_photo"
  | "no_slug"
  | "archived";

export interface DirectListing {
  id: string;
  status: ListingStatus;
  nightlyPriceMinor: number;
  currency: string;
}

export interface Website {
  propertyId: string;
  slug: string | null;
  published: boolean;
  publishedAt: string | null;
  title: string;
  summary: string;
  description: string;
  neighbourhood: string;
  minNights: number;
  maxNights: number;
  directListing: DirectListing | null;
  publicPhotoCount: number;
  publicUrlPath: string | null;
  problems: PublishProblem[];
}

export type WebsiteInput = z.infer<typeof websiteInput>;
