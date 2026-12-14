import { z } from "zod";

import { MAX_AMENITIES, propertyKindValues, spaceTypeValues } from "@superhost/validation";
import type { Property, PropertyInput } from "@superhost/validation";

export type PropertyBody = Omit<PropertyInput, "wifiPassword" | "doorCode"> & {
  wifiPassword?: string | null;
  doorCode?: string | null;
};

export interface SecretClears {
  wifiPassword: boolean;
  doorCode: boolean;
}

/*
 * The property form, as the operator types it. Inputs are strings; `toPropertyBody` turns them
 * into the exact PropertyInput the API takes (api.md §4). The server validates again.
 */

const TIME = /^$|^([01]\d|2[0-3]):[0-5]\d$/;
const COUNT = /^$|^\d{1,3}$/;

export const propertyFormSchema = z.object({
  kind: z.enum(propertyKindValues),
  spaceType: z.enum(spaceTypeValues),
  name: z.string().trim().min(1, "Name the property.").max(120, "Use at most 120 characters."),
  line1: z.string().max(120, "Use at most 120 characters."),
  line2: z.string().max(120, "Use at most 120 characters."),
  city: z.string().max(120, "Use at most 120 characters."),
  region: z.string().max(120, "Use at most 120 characters."),
  postalCode: z.string().max(40, "Use at most 40 characters."),
  countryCode: z.string().regex(/^([A-Z]{2})?$/, "Use a 2-letter code, such as GH."),
  timezone: z.string().min(1, "Choose a time zone."),
  bedrooms: z.string().regex(COUNT, "Enter a whole number."),
  bathrooms: z.string().regex(COUNT, "Enter a whole number."),
  halfBathrooms: z.string().regex(COUNT, "Enter a whole number."),
  maxGuests: z.string().regex(COUNT, "Enter a whole number."),
  checkInTime: z.string().regex(TIME, "Use HH:MM, 24-hour."),
  checkOutTime: z.string().regex(TIME, "Use HH:MM, 24-hour."),
  wifiName: z.string().max(120, "Use at most 120 characters."),
  wifiPassword: z.string().max(120, "Use at most 120 characters."),
  doorCode: z.string().max(40, "Use at most 40 characters."),
  parkingInfo: z.string().max(1000, "Use at most 1000 characters."),
  houseRules: z.string().max(4000, "Use at most 4000 characters."),
  amenities: z
    .array(z.string().min(1, "Choose an amenity.").max(40, "Use at most 40 characters."))
    .max(MAX_AMENITIES, `Use at most ${MAX_AMENITIES} amenities.`),
  notes: z.string().max(4000, "Use at most 4000 characters."),
});

export type PropertyFormValues = z.infer<typeof propertyFormSchema>;

export const TIME_ZONES = [
  "America/New_York",
  "America/Chicago",
  "America/Denver",
  "America/Los_Angeles",
  "America/Anchorage",
  "Pacific/Honolulu",
  "America/Toronto",
  "America/Vancouver",
  "America/Mexico_City",
  "America/Sao_Paulo",
  "Europe/London",
  "Europe/Paris",
  "Europe/Berlin",
  "Africa/Lagos",
  "Africa/Johannesburg",
  "Asia/Dubai",
  "Asia/Kolkata",
  "Asia/Singapore",
  "Asia/Tokyo",
  "Australia/Sydney",
  "UTC",
] as const;

export function emptyPropertyValues(timezone: string): PropertyFormValues {
  return {
    kind: "apartment",
    spaceType: "other",
    name: "",
    line1: "",
    line2: "",
    city: "",
    region: "",
    postalCode: "",
    countryCode: "GH",
    timezone,
    bedrooms: "",
    bathrooms: "",
    halfBathrooms: "",
    maxGuests: "",
    checkInTime: "15:00",
    checkOutTime: "11:00",
    wifiName: "",
    wifiPassword: "",
    doorCode: "",
    parkingInfo: "",
    houseRules: "",
    amenities: [],
    notes: "",
  };
}

export function propertyToValues(property: Property): PropertyFormValues {
  return {
    kind: property.kind,
    spaceType: property.spaceType ?? "other",
    name: property.name,
    line1: property.address.line1,
    line2: property.address.line2,
    city: property.address.city,
    region: property.address.region,
    postalCode: property.address.postalCode,
    countryCode: property.address.countryCode ?? "",
    timezone: property.timezone,
    bedrooms: String(property.bedrooms),
    bathrooms: String(property.bathrooms),
    halfBathrooms: String(property.halfBathrooms),
    maxGuests: String(property.maxGuests),
    checkInTime: property.checkInTime,
    checkOutTime: property.checkOutTime,
    wifiName: property.wifiName,
    wifiPassword: property.access.wifiPassword ?? "",
    doorCode: property.access.doorCode ?? "",
    parkingInfo: property.parkingInfo,
    houseRules: property.houseRules,
    amenities: property.amenities,
    notes: property.notes,
  };
}

export function toPropertyBody(
  values: PropertyFormValues,
  clears: SecretClears = { wifiPassword: false, doorCode: false },
): PropertyBody {
  const body: PropertyBody = {
    kind: values.kind,
    ...(values.kind === "space" ? { spaceType: values.spaceType } : {}),
    name: values.name.trim(),
    address: {
      line1: values.line1,
      line2: values.line2,
      city: values.city,
      region: values.region,
      postalCode: values.postalCode,
      ...(values.countryCode ? { countryCode: values.countryCode } : {}),
    },
    timezone: values.timezone,
    checkInTime: values.checkInTime || "15:00",
    checkOutTime: values.checkOutTime || "11:00",
    wifiName: values.kind === "space" ? "" : values.wifiName,
    parkingInfo: values.kind === "space" ? "" : values.parkingInfo,
    houseRules: values.houseRules,
    amenities: values.amenities.map((item) => item.trim()).filter(Boolean),
    notes: values.notes,
  };

  // A blank secret means "keep the current value": the form shows the stored one, so an unchanged
  // field re-sends it, and an empty one is left out of the PATCH. "Clear" sends null, which PATCH
  // turns into a cleared secret (api.md §0). The form has no clear on create, so null never reaches
  // POST.
  if (values.kind !== "space") {
    if (clears.wifiPassword) body.wifiPassword = null;
    else if (values.wifiPassword !== "") body.wifiPassword = values.wifiPassword;
    if (clears.doorCode) body.doorCode = null;
    else if (values.doorCode !== "") body.doorCode = values.doorCode;
  }

  const counts = {
    bedrooms: values.kind === "space" ? "0" : values.bedrooms,
    bathrooms: values.kind === "space" ? "0" : values.bathrooms,
    halfBathrooms: values.kind === "space" ? "0" : values.halfBathrooms,
    maxGuests: values.maxGuests,
  } as const;
  for (const [key, raw] of Object.entries(counts)) {
    if (raw !== "") body[key as keyof typeof counts] = Number(raw);
  }
  return body;
}

export function formIssue(
  values: PropertyFormValues,
): { field: keyof PropertyFormValues; message: string } | null {
  const counts: (keyof PropertyFormValues)[] = ["bedrooms", "bathrooms", "halfBathrooms"];
  for (const field of counts) {
    const raw = values[field];
    if (raw !== "" && Number(raw) > 50) return { field, message: "Use 50 or fewer." };
  }
  if (values.maxGuests !== "" && (Number(values.maxGuests) < 1 || Number(values.maxGuests) > 100)) {
    return { field: "maxGuests", message: "Use between 1 and 100." };
  }
  if (values.kind === "space" && values.checkOutTime <= values.checkInTime)
    return {
      field: "checkOutTime",
      message: "The closing time must be after the opening time.",
    };
  if (values.amenities.length > MAX_AMENITIES)
    return { field: "amenities", message: `Use at most ${MAX_AMENITIES} amenities.` };
  if (values.amenities.some((item) => item.trim().length === 0 || item.length > 40))
    return { field: "amenities", message: "Use amenities of 1 to 40 characters." };
  return null;
}
