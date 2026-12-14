import { z } from "zod";

/*
 * Primitives shared by every request schema.
 * Requests are camelCase and strict: unknown keys are rejected.
 */

export const uuid = z.uuid();

export const memberRoleValues = ["owner", "admin", "member"] as const;
export const memberRole = z.enum(memberRoleValues);
export type MemberRole = z.infer<typeof memberRole>;

export const invitationStatusValues = ["pending", "accepted", "revoked"] as const;
export const invitationStatus = z.enum(invitationStatusValues);
export type InvitationStatus = z.infer<typeof invitationStatus>;

const DATE_RE = /^\d{4}-\d{2}-\d{2}$/;
const TIME_RE = /^([01]\d|2[0-3]):[0-5]\d$/;
const CURRENCY_RE = /^[A-Z]{3}$/;
const TIMEZONE_RE = /^UTC$|^[A-Za-z_]+(\/[A-Za-z0-9_+-]+){1,2}$/;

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
  .refine(isRealDate, "is not a real date");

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
