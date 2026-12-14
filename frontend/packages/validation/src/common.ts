import { z } from "zod";

/*
 * Primitives shared by every request schema (api.md §0, data-model.md §4).
 * Requests are camelCase and strict: unknown keys are rejected.
 */

export const uuid = z.uuid();

export const memberRoleValues = [
  "owner",
  "admin",
  "manager",
  "support",
  "cleaner",
  "maintenance",
] as const;
export const memberRole = z.enum(memberRoleValues);
export type MemberRole = z.infer<typeof memberRole>;

export const invitationStatusValues = ["pending", "accepted", "revoked"] as const;
export const invitationStatus = z.enum(invitationStatusValues);
export type InvitationStatus = z.infer<typeof invitationStatus>;

export const channelValues = ["airbnb", "vrbo", "booking", "direct"] as const;
export const channel = z.enum(channelValues);
export type Channel = z.infer<typeof channel>;

export const listingStatusValues = ["active", "paused", "draft"] as const;
export const listingStatus = z.enum(listingStatusValues);
export type ListingStatus = z.infer<typeof listingStatus>;

export const propertyKindValues = ["apartment", "space"] as const;
export const propertyKind = z.enum(propertyKindValues);
export type PropertyKind = z.infer<typeof propertyKind>;

export const spaceTypeValues = [
  "pool",
  "event_space",
  "garden",
  "rooftop",
  "terrace",
  "courtyard",
  "meeting_room",
  "studio",
  "kitchen",
  "other",
] as const;
export const spaceType = z.enum(spaceTypeValues);
export type SpaceType = z.infer<typeof spaceType>;

export const spaceTypeOptions: readonly { value: SpaceType; label: string }[] = [
  { value: "pool", label: "Pool" },
  { value: "event_space", label: "Event space" },
  { value: "garden", label: "Garden" },
  { value: "rooftop", label: "Rooftop" },
  { value: "terrace", label: "Terrace" },
  { value: "courtyard", label: "Courtyard" },
  { value: "meeting_room", label: "Meeting room" },
  { value: "studio", label: "Studio" },
  { value: "kitchen", label: "Kitchen" },
  { value: "other", label: "Other space" },
];

export function spaceTypeLabel(value: SpaceType | null | undefined): string {
  if (!value) return "Space";
  return spaceTypeOptions.find((option) => option.value === value)?.label ?? "Space";
}

export const reservationStatusValues = [
  "tentative",
  "confirmed",
  "checked_in",
  "checked_out",
  "cancelled",
] as const;
export const reservationStatus = z.enum(reservationStatusValues);
export type ReservationStatus = z.infer<typeof reservationStatus>;

export const calendarSourceValues = ["manual", "ical", "website"] as const;
export const calendarSource = z.enum(calendarSourceValues);
export type CalendarSource = z.infer<typeof calendarSource>;

export const icalSyncStatusValues = ["ok", "error"] as const;
export const icalSyncStatus = z.enum(icalSyncStatusValues);
export type IcalSyncStatus = z.infer<typeof icalSyncStatus>;

export const cleaningKindValues = ["turnover", "adhoc"] as const;
export const cleaningKind = z.enum(cleaningKindValues);
export type CleaningKind = z.infer<typeof cleaningKind>;

export const cleaningStatusValues = ["scheduled", "in_progress", "done", "issue"] as const;
export const cleaningStatus = z.enum(cleaningStatusValues);
export type CleaningStatus = z.infer<typeof cleaningStatus>;

export const ticketPriorityValues = ["low", "medium", "high", "urgent"] as const;
export const ticketPriority = z.enum(ticketPriorityValues);
export type TicketPriority = z.infer<typeof ticketPriority>;

export const ticketStatusValues = ["open", "in_progress", "waiting", "resolved"] as const;
export const ticketStatus = z.enum(ticketStatusValues);
export type TicketStatus = z.infer<typeof ticketStatus>;

export const uploadEntityValues = [
  "property",
  "listing",
  "maintenance_ticket",
  "cleaning_task",
] as const;
export const uploadEntity = z.enum(uploadEntityValues);
export type UploadEntity = z.infer<typeof uploadEntity>;

export const uploadKindValues = ["image", "document"] as const;
export const uploadKind = z.enum(uploadKindValues);
export type UploadKind = z.infer<typeof uploadKind>;

export const uploadContentTypeValues = [
  "image/jpeg",
  "image/png",
  "image/webp",
  "image/heic",
  "application/pdf",
] as const;
export const uploadContentType = z.enum(uploadContentTypeValues);

export const MAX_UPLOAD_BYTES = 26_214_400;

const DATE_RE = /^\d{4}-\d{2}-\d{2}$/;
const TIME_RE = /^([01]\d|2[0-3]):[0-5]\d$/;
const CURRENCY_RE = /^[A-Z]{3}$/;
const TIMEZONE_RE = /^UTC$|^[A-Za-z_]+(\/[A-Za-z0-9_+-]+){1,2}$/;
const BLOB_HOST_RE = /^[a-z0-9]+\.public\.blob\.vercel-storage\.com$/;

export function isRealDate(value: string): boolean {
  if (!DATE_RE.test(value)) return false;
  const [y, m, d] = value.split("-").map(Number);
  if (y === undefined || m === undefined || d === undefined) return false;
  const date = new Date(Date.UTC(y, m - 1, d));
  return date.getUTCFullYear() === y && date.getUTCMonth() === m - 1 && date.getUTCDate() === d;
}

export const isoDate = z
  .string()
  .regex(DATE_RE, "must be a date as YYYY-MM-DD")
  .refine(isRealDate, "is not a real calendar date");

export const timeOfDay = z.string().regex(TIME_RE, "must be a time as HH:MM (24h)");

export const currency = z
  .string()
  .regex(CURRENCY_RE, "must be a 3-letter upper-case currency code");

export const timezone = z
  .string()
  .max(64)
  .regex(TIMEZONE_RE, "must be an IANA zone such as America/New_York or UTC");

export function text(min: number, max: number) {
  return z
    .string()
    .min(min, `must be at least ${min} characters`)
    .max(max, `must be at most ${max} characters`);
}

export function minorAmount(max = Number.MAX_SAFE_INTEGER) {
  return z.number().int("must be a whole number of minor units").min(0).max(max);
}

export const httpsUrl = z
  .string()
  .max(2048, "must be at most 2048 characters")
  .refine((value) => {
    try {
      return new URL(value).protocol === "https:";
    } catch {
      return false;
    }
  }, "must be an https:// URL");

export const blobUrl = httpsUrl.refine((value) => {
  try {
    return BLOB_HOST_RE.test(new URL(value).hostname);
  } catch {
    return false;
  }
}, "must be a Vercel Blob URL");

export const email = z.email("must be a valid email address").max(254);

export const pageQuery = z.strictObject({
  limit: z.coerce.number().int().min(1).max(100).optional(),
  cursor: z.string().min(1).max(512).optional(),
});

export const emptyBody = z.strictObject({});

export interface Page<T> {
  data: T[];
  nextCursor: string | null;
}
