import { z } from "zod";

import {
  channelValues,
  type Listing,
  type ListingInput,
  type ListingPatch,
  listingStatusValues,
} from "@superhost/validation";

// Relative, not "@/": the node test runner loads this file without the app's path aliases.
import { parseMoneyInput, toMoneyInput } from "../../lib/money.ts";

/*
 * The listing form as typed. Prices are typed as decimals and sent as minor units (api.md §5).
 * Blank URLs are omitted on create and sent as null on edit, which clears them. A direct listing
 * has no URLs.
 */

export function hasChannelLinks(channel: Listing["channel"]): boolean {
  return channel !== "direct";
}

function urlProblem(value: string): string | undefined {
  if (value === "") return undefined;
  if (value.length > 2048) return "Use at most 2048 characters.";
  if (!value.startsWith("https://")) return "Use an https:// address.";
  return undefined;
}

export const listingFormSchema = z
  .object({
    propertyId: z.string(),
    channel: z.enum(channelValues),
    title: z.string().trim().min(1, "Enter a title.").max(200, "Use at most 200 characters."),
    externalUrl: z.string(),
    nightlyPrice: z.string().regex(/^\d+(\.\d{0,2})?$/, "Enter a price, such as 325 or 325.50."),
    currency: z.string().regex(/^[A-Z]{3}$/, "Use a 3-letter code, such as GHS."),
    status: z.enum(listingStatusValues),
    icalImportUrl: z.string(),
  })
  .superRefine((values, ctx) => {
    // Hidden fields must never block saving: a direct listing's URLs are not shown or sent.
    if (!hasChannelLinks(values.channel)) return;
    for (const field of ["externalUrl", "icalImportUrl"] as const) {
      const message = urlProblem(values[field]);
      if (message) ctx.addIssue({ code: "custom", message, path: [field] });
    }
  });

export type ListingFormValues = z.infer<typeof listingFormSchema>;

export function emptyListingValues(currency: string, propertyId = ""): ListingFormValues {
  return {
    propertyId,
    channel: "airbnb",
    title: "",
    externalUrl: "",
    nightlyPrice: "",
    currency,
    status: "draft",
    icalImportUrl: "",
  };
}

export function listingToValues(listing: Listing): ListingFormValues {
  return {
    propertyId: listing.propertyId,
    channel: listing.channel,
    title: listing.title,
    externalUrl: listing.externalUrl ?? "",
    nightlyPrice: toMoneyInput(listing.nightlyPriceMinor),
    currency: listing.currency,
    status: listing.status,
    icalImportUrl: listing.icalImportUrl ?? "",
  };
}

export function toListingBody(
  values: ListingFormValues,
  mode: "create" | "edit",
): ListingInput | ListingPatch | null {
  const nightlyPriceMinor = parseMoneyInput(values.nightlyPrice);
  if (nightlyPriceMinor === null) return null;
  const linked = hasChannelLinks(values.channel);
  const externalUrl = linked ? values.externalUrl : "";
  const icalImportUrl = linked ? values.icalImportUrl : "";

  if (mode === "create") {
    return {
      propertyId: values.propertyId,
      channel: values.channel,
      title: values.title.trim(),
      nightlyPriceMinor,
      currency: values.currency,
      status: values.status,
      ...(externalUrl ? { externalUrl } : {}),
      ...(icalImportUrl ? { icalImportUrl } : {}),
    };
  }

  return {
    channel: values.channel,
    title: values.title.trim(),
    nightlyPriceMinor,
    currency: values.currency,
    status: values.status,
    externalUrl: externalUrl || null,
    icalImportUrl: icalImportUrl || null,
  };
}
