import { z } from "zod";

import type { PublishProblem, Website, WebsiteInput } from "@superhost/validation";

/*
 * The Website tab's form, as the operator types it (design-tokens.md §7.3). Inputs are strings;
 * `websiteBody` turns them into the exact WebsiteInput (api.md §17.3). The server validates again.
 */

const SLUG = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const COUNT = /^\d{1,2}$/;

export const websiteFormSchema = z.object({
  slug: z
    .string()
    .max(80, "Use at most 80 characters.")
    .refine(
      (value) => value === "" || (value.length >= 3 && SLUG.test(value)),
      "Use 3-80 lowercase characters, words separated by single hyphens.",
    ),
  published: z.boolean(),
  title: z.string().max(120, "Use at most 120 characters."),
  summary: z.string().max(280, "Use at most 280 characters."),
  description: z.string().max(5000, "Use at most 5000 characters."),
  neighbourhood: z.string().max(80, "Use at most 80 characters."),
  minNights: z.string().regex(COUNT, "Enter a whole number."),
  maxNights: z.string().regex(COUNT, "Enter a whole number."),
});

export type WebsiteFormValues = z.infer<typeof websiteFormSchema>;

export function websiteToValues(website: Website): WebsiteFormValues {
  return {
    slug: website.slug ?? "",
    published: website.published,
    title: website.title,
    summary: website.summary,
    description: website.description,
    neighbourhood: website.neighbourhood,
    minNights: String(website.minNights),
    maxNights: String(website.maxNights),
  };
}

export function websiteBody(values: WebsiteFormValues): WebsiteInput {
  const slug = values.slug.trim();
  return {
    slug: slug === "" ? null : slug,
    published: values.published,
    title: values.title.trim(),
    summary: values.summary.trim(),
    description: values.description.trim(),
    neighbourhood: values.neighbourhood.trim(),
    minNights: Number(values.minNights),
    maxNights: Number(values.maxNights),
  };
}

export function nightsIssue(
  values: WebsiteFormValues,
): { field: "minNights" | "maxNights"; message: string } | null {
  const min = Number(values.minNights);
  const max = Number(values.maxNights);
  if (!Number.isInteger(min) || min < 1 || min > 30) {
    return { field: "minNights", message: "Use between 1 and 30 nights." };
  }
  if (!Number.isInteger(max) || max < 1 || max > 90) {
    return { field: "maxNights", message: "Use between 1 and 90 nights." };
  }
  if (min > max) {
    return { field: "maxNights", message: "The longest stay cannot be shorter than the shortest." };
  }
  return null;
}

export const PROBLEM_LABEL: Record<PublishProblem, string> = {
  no_direct_listing: "the property needs exactly one active direct listing",
  zero_price: "the direct listing has no nightly price",
  no_public_photo: "no photo is shown on the website",
  no_slug: "the property has no web address",
  archived: "the property is archived",
};

export function blockingProblems(website: Website): PublishProblem[] {
  return website.problems.filter((problem) => problem !== "no_public_photo");
}
