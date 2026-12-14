import { z } from "zod";

import { parseMoneyInput } from "../../lib/money.ts";
import { canManage, type StaffRole } from "../../lib/roles.ts";

/*
 * Quoting or declining one pending dynamic add-on (api.md §31.4). The body carries exactly one of
 * a positive priceMinor or decline: true. Owner, admin and manager may quote; support sees the card
 * read-only, and every role is disabled once the stay leaves confirmed or a payment has started.
 */

export const PAYMENT_STARTED_MESSAGE = "Payment has started. The price can no longer change.";
export const NOT_CONFIRMED_MESSAGE =
  "The price can only be set while the reservation is confirmed.";
export const QUOTE_ROLE_MESSAGE = "Only an owner, admin or manager can change a price.";
export const FIXED_PRICE_MESSAGE = "This experience has a fixed price and cannot be quoted.";

export const quoteInputSchema = z.union([
  z.strictObject({ priceMinor: z.number().int().positive() }),
  z.strictObject({ decline: z.literal(true) }),
]);

export type QuotePayload = z.infer<typeof quoteInputSchema>;

export const quoteFormSchema = z
  .object({
    price: z
      .string()
      .trim()
      .min(1, "Enter a price.")
      .regex(/^\d+(\.\d{1,2})?$/, "Enter a price, such as 450 or 450.00."),
  })
  .superRefine((values, ctx) => {
    const minor = parseMoneyInput(values.price);
    if (minor === null || minor <= 0) {
      ctx.addIssue({
        code: "custom",
        message: "Enter a price greater than zero.",
        path: ["price"],
      });
    }
  });

export type QuoteFormValues = z.infer<typeof quoteFormSchema>;

export function toQuotePayload(values: QuoteFormValues): QuotePayload | null {
  const priceMinor = parseMoneyInput(values.price);
  return priceMinor !== null && priceMinor > 0 ? { priceMinor } : null;
}

export function paymentStartedFromStatus(status: string): boolean {
  return status === "paid" || status === "refunded" || status === "pending";
}

export interface QuoteGate {
  showControls: boolean;
  disabled: boolean;
  reason: string | null;
}

export function quoteGate(
  role: StaffRole,
  reservationStatus: string,
  paymentStarted: boolean,
): QuoteGate {
  if (!canManage(role)) {
    return { showControls: false, disabled: true, reason: QUOTE_ROLE_MESSAGE };
  }
  if (paymentStarted) {
    return { showControls: true, disabled: true, reason: PAYMENT_STARTED_MESSAGE };
  }
  if (reservationStatus !== "confirmed") {
    return { showControls: true, disabled: true, reason: NOT_CONFIRMED_MESSAGE };
  }
  return { showControls: true, disabled: false, reason: null };
}
