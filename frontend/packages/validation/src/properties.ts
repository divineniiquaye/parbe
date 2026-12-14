import { z } from "zod";

import { MAX_AMENITIES } from "./amenities.ts";
import {
  propertyKind,
  type PropertyKind,
  spaceType,
  type SpaceType,
  text,
  timeOfDay,
  timezone,
} from "./common.ts";

/* Properties and the turnover checklist (api.md §4). */

const countryCode = z.string().regex(/^[A-Z]{2}$/, "must be a 2-letter upper-case country code");

export const addressInput = z.strictObject({
  line1: text(0, 120).optional(),
  line2: text(0, 120).optional(),
  city: text(0, 120).optional(),
  region: text(0, 120).optional(),
  postalCode: text(0, 40).optional(),
  countryCode: countryCode.optional(),
});

const addressPatch = addressInput.extend({ countryCode: countryCode.nullable().optional() });

/* The vault secrets. Create takes a string; PATCH also takes null to clear one (api.md §0). */
const wifiPasswordText = text(0, 120);
const doorCodeText = text(0, 40);

export const propertyInput = z.strictObject({
  name: text(1, 120),
  kind: propertyKind.optional(),
  spaceType: spaceType.optional(),
  address: addressInput.optional(),
  timezone: timezone.optional(),
  bedrooms: z.number().int().min(0).max(50).optional(),
  bathrooms: z.number().int().min(0).max(50).optional(),
  halfBathrooms: z.number().int().min(0).max(50).optional(),
  maxGuests: z.number().int().min(1).max(100).optional(),
  checkInTime: timeOfDay.optional(),
  checkOutTime: timeOfDay.optional(),
  wifiName: text(0, 120).optional(),
  wifiPassword: wifiPasswordText.optional(),
  doorCode: doorCodeText.optional(),
  parkingInfo: text(0, 1000).optional(),
  houseRules: text(0, 4000).optional(),
  amenities: z
    .array(text(1, 40))
    .max(MAX_AMENITIES, `must have at most ${MAX_AMENITIES} amenities`)
    .optional(),
  notes: text(0, 4000).optional(),
});

export const propertyPatch = propertyInput.partial().extend({
  address: addressPatch.optional(),
  wifiPassword: wifiPasswordText.nullable().optional(),
  doorCode: doorCodeText.nullable().optional(),
});

export const checklistInput = z.strictObject({
  items: z
    .array(
      z.strictObject({
        label: text(1, 200),
      }),
    )
    .max(50, "must have at most 50 checklist items"),
});

/* ---- response types ---- */

export interface PropertyAddress {
  line1: string;
  line2: string;
  city: string;
  region: string;
  postalCode: string;
  countryCode: string | null;
}

export interface PropertyAccess {
  visible: boolean;
  wifiPassword: string | null;
  doorCode: string | null;
}

export interface Property {
  id: string;
  kind: PropertyKind;
  spaceType: SpaceType | null;
  name: string;
  address: PropertyAddress;
  timezone: string;
  bedrooms: number;
  bathrooms: number;
  halfBathrooms: number;
  maxGuests: number;
  checkInTime: string;
  checkOutTime: string;
  wifiName: string;
  parkingInfo: string;
  houseRules: string;
  amenities: string[];
  notes: string;
  access: PropertyAccess;
  listingCount: number;
  coverPhotoUrl: string | null;
  archivedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface ChecklistItem {
  id: string;
  position: number;
  label: string;
}

export type PropertyInput = z.infer<typeof propertyInput>;
export type PropertyPatch = z.infer<typeof propertyPatch>;
export type ChecklistInput = z.infer<typeof checklistInput>;
