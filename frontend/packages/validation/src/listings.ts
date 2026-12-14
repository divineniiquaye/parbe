import { z } from "zod";

import { channel, currency, httpsUrl, listingStatus, minorAmount, text, uuid } from "./common.ts";
import type { Channel, IcalSyncStatus, ListingStatus } from "./common.ts";

/* Listings and iCal sync (api.md §5). */

export const listingInput = z.strictObject({
  propertyId: uuid,
  channel,
  title: text(1, 200),
  externalUrl: httpsUrl.optional(),
  nightlyPriceMinor: minorAmount(),
  currency: currency.optional(),
  status: listingStatus.optional(),
  icalImportUrl: httpsUrl.optional(),
});

export const listingPatch = z.strictObject({
  channel: channel.optional(),
  title: text(1, 200).optional(),
  externalUrl: httpsUrl.nullable().optional(),
  nightlyPriceMinor: minorAmount().optional(),
  currency: currency.optional(),
  status: listingStatus.optional(),
  icalImportUrl: httpsUrl.nullable().optional(),
});

/* ---- response types ---- */

export interface Listing {
  id: string;
  propertyId: string;
  propertyName: string;
  channel: Channel;
  title: string;
  externalUrl: string | null;
  nightlyPriceMinor: number;
  currency: string;
  status: ListingStatus;
  icalImportUrl: string | null;
  icalExportPath: string | null;
  lastSyncedAt: string | null;
  lastSyncStatus: IcalSyncStatus | null;
  lastSyncError: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface IcalConflict {
  uid: string;
  start: string;
  end: string;
  reason: string;
}

export interface IcalSyncResult {
  listingId: string;
  syncedAt: string;
  reservationsCreated: number;
  reservationsUpdated: number;
  reservationsCancelled: number;
  blocksCreated: number;
  blocksDeleted: number;
  conflicts: IcalConflict[];
}

export type ListingInput = z.infer<typeof listingInput>;
export type ListingPatch = z.infer<typeof listingPatch>;
