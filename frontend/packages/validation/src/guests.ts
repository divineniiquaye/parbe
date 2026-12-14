import { z } from "zod";

import { isoDate } from "./common.ts";

/*
 * Admin guests (api.md §22, data-model.md §10.3): the guest key, the restriction bodies and the
 * two rules the screens can check without the API (an end date for a suspension, the 730-day
 * window). Requests are camelCase and strict, exactly as the API takes them.
 */

export const guestRestrictionKindValues = ["suspended", "banned"] as const;
export const guestRestrictionKind = z.enum(guestRestrictionKindValues);
export type GuestRestrictionKind = z.infer<typeof guestRestrictionKind>;

const GUEST_KEY_RE =
  /^(?:u_[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}|[ep]_[0-9a-f]{32})$/;

export const guestKey = z.string().regex(GUEST_KEY_RE, "must be a guest key");
export type GuestKey = z.infer<typeof guestKey>;

export const MAX_SUSPENSION_DAYS = 730;

const DAY_MS = 24 * 60 * 60 * 1000;

function dayNumber(iso: string): number {
  const [year, month, day] = iso.split("-").map(Number);
  return Math.floor(Date.UTC(year ?? 1970, (month ?? 1) - 1, day ?? 1) / DAY_MS);
}

export function suspensionEndProblem(untilOn: string, today: string): string | undefined {
  if (untilOn <= today) return "Choose a date after today.";
  if (dayNumber(untilOn) - dayNumber(today) > MAX_SUSPENSION_DAYS) {
    return "Choose a date within 730 days.";
  }
  return undefined;
}

const restrictionReason = z
  .string()
  .trim()
  .min(3, "Use at least 3 characters.")
  .max(500, "Use at most 500 characters.");

export const guestRestrictionInput = z
  .strictObject({
    kind: guestRestrictionKind,
    untilOn: isoDate.optional(),
    reason: restrictionReason,
  })
  .superRefine((value, ctx) => {
    if (value.kind === "suspended" && value.untilOn === undefined) {
      ctx.addIssue({
        code: "custom",
        message: "Choose the date the suspension ends.",
        path: ["untilOn"],
      });
    }
    if (value.kind === "banned" && value.untilOn !== undefined) {
      ctx.addIssue({ code: "custom", message: "A ban has no end date.", path: ["untilOn"] });
    }
  });

export type GuestRestrictionInput = z.infer<typeof guestRestrictionInput>;

export function guestRestrictionInputFor(today: string) {
  return guestRestrictionInput.superRefine((value, ctx) => {
    if (value.kind !== "suspended" || value.untilOn === undefined) return;
    const message = suspensionEndProblem(value.untilOn, today);
    if (message) ctx.addIssue({ code: "custom", message, path: ["untilOn"] });
  });
}

export const guestLiftInput = z.strictObject({ reason: restrictionReason });
export type GuestLiftInput = z.infer<typeof guestLiftInput>;
