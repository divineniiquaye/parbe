import { z } from "zod";

// Relative, not "@/": the node test runner loads this file without the app's path aliases.
import { parseMoneyInput, toMoneyInput } from "../../lib/money.ts";
import type { Experience, PricingMode } from "./types.ts";

/*
 * The experience editor as typed (api.md §31.2). Inputs are strings; `toExperienceBody` turns them
 * into the exact body the API takes. A fixed experience needs a positive price; a dynamic one sends
 * none. The API validates again on every request.
 */

export const pricingModeValues = ["fixed", "dynamic"] as const;

export const EXPERIENCE_CURRENCIES = [
  "GHS",
  "USD",
  "EUR",
  "GBP",
  "CAD",
  "AUD",
  "NZD",
  "MXN",
  "JPY",
] as const;

const PRICE_RE = /^\d+(\.\d{1,2})?$/;
const POSITION_RE = /^$|^\d{1,3}$/;

function priceProblem(value: string): string | undefined {
  const price = value.trim();
  if (!PRICE_RE.test(price)) return "Enter a price, such as 450 or 450.00.";
  const minor = parseMoneyInput(price);
  if (minor === null || minor <= 0) return "Enter a price greater than zero.";
  return undefined;
}

function imageProblem(value: string): string | undefined {
  const url = value.trim();
  if (url === "") return undefined;
  if (url.length > 2048) return "Use at most 2048 characters.";
  if (/\s/.test(url)) return "Use an address without spaces.";
  if (url.startsWith("//")) return "Use an https:// address or a site path starting with /.";
  if (url.startsWith("/")) return undefined;
  if (!url.startsWith("https://")) {
    return "Use an https:// address or a site path starting with /.";
  }
  try {
    return new URL(url).protocol === "https:"
      ? undefined
      : "Use an https:// address or a site path starting with /.";
  } catch {
    return "Use an https:// address or a site path starting with /.";
  }
}

export const experienceFormSchema = z
  .object({
    title: z
      .string()
      .trim()
      .min(3, "Use at least 3 characters.")
      .max(120, "Use at most 120 characters."),
    summary: z
      .string()
      .trim()
      .min(3, "Use at least 3 characters.")
      .max(300, "Use at most 300 characters."),
    pricingMode: z.enum(pricingModeValues),
    price: z.string(),
    currency: z.string().regex(/^[A-Z]{3}$/, "Use a 3-letter code, such as GHS."),
    imageUrl: z.string(),
    position: z.string().regex(POSITION_RE, "Enter a whole number from 0 to 999."),
    active: z.boolean(),
  })
  .superRefine((values, ctx) => {
    // The price field is hidden for dynamic pricing, so a stale value must never block saving.
    if (values.pricingMode === "fixed") {
      const message = priceProblem(values.price);
      if (message) ctx.addIssue({ code: "custom", message, path: ["price"] });
    }
    const image = imageProblem(values.imageUrl);
    if (image) ctx.addIssue({ code: "custom", message: image, path: ["imageUrl"] });
  });

export type ExperienceFormValues = z.infer<typeof experienceFormSchema>;

export interface ExperienceBody {
  title: string;
  summary: string;
  pricingMode: PricingMode;
  priceMinor: number | null;
  currency: string;
  imageUrl?: string | null;
  position: number;
  active: boolean;
}

export const experienceBodySchema = z
  .strictObject({
    title: z.string().trim().min(3).max(120),
    summary: z.string().trim().min(3).max(300),
    pricingMode: z.enum(pricingModeValues),
    priceMinor: z.number().int().positive().nullable(),
    currency: z.string().regex(/^[A-Z]{3}$/),
    imageUrl: z.string().max(2048).nullable().optional(),
    position: z.number().int().min(0).max(999),
    active: z.boolean(),
  })
  .superRefine((body, ctx) => {
    if (body.pricingMode === "fixed" && body.priceMinor === null) {
      ctx.addIssue({
        code: "custom",
        message: "A fixed experience needs a price.",
        path: ["priceMinor"],
      });
    }
    if (body.pricingMode === "dynamic" && body.priceMinor !== null) {
      ctx.addIssue({
        code: "custom",
        message: "A dynamic experience has no price.",
        path: ["priceMinor"],
      });
    }
    if (body.imageUrl) {
      const message = imageProblem(body.imageUrl);
      if (message) ctx.addIssue({ code: "custom", message, path: ["imageUrl"] });
    }
  });

export function emptyExperienceValues(currency: string): ExperienceFormValues {
  return {
    title: "",
    summary: "",
    pricingMode: "fixed",
    price: "",
    currency,
    imageUrl: "",
    position: "0",
    active: true,
  };
}

export function experienceToValues(experience: Experience): ExperienceFormValues {
  return {
    title: experience.title,
    summary: experience.summary,
    pricingMode: experience.pricingMode,
    price: toMoneyInput(experience.priceMinor),
    currency: experience.currency,
    imageUrl: experience.imageUrl ?? "",
    position: String(experience.position),
    active: experience.active,
  };
}

export function toExperienceBody(
  values: ExperienceFormValues,
  mode: "create" | "edit",
): ExperienceBody | null {
  const priceMinor = values.pricingMode === "fixed" ? parseMoneyInput(values.price) : null;
  if (values.pricingMode === "fixed" && (priceMinor === null || priceMinor <= 0)) return null;
  const imageUrl = values.imageUrl.trim();
  return {
    title: values.title.trim(),
    summary: values.summary.trim(),
    pricingMode: values.pricingMode,
    priceMinor,
    currency: values.currency,
    ...(imageUrl ? { imageUrl } : mode === "edit" ? { imageUrl: null } : {}),
    position: values.position === "" ? 0 : Number(values.position),
    active: values.active,
  };
}
