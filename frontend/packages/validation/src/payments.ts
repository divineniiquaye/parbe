import { z } from "zod";

import { currency, minorAmount, uuid } from "./common.ts";

/*
 * Payments and recorded refunds (api.md §29, data-model.md §10.6). Read-only: a refund is issued in
 * the Paystack dashboard and this package only names what Paystack reported, so no schema here
 * describes a refund request, a card or a customer. Every amount is a whole non-negative number of
 * minor units; statuses are the API's own enums, never free strings.
 */

export const paymentModeValues = ["test", "live"] as const;
export const paymentMode = z.enum(paymentModeValues);
export type PaymentMode = z.infer<typeof paymentMode>;

export const paymentAttemptStatusValues = ["initialized", "paid", "failed", "abandoned"] as const;
export const paymentAttemptStatus = z.enum(paymentAttemptStatusValues);
export type PaymentAttemptStatus = z.infer<typeof paymentAttemptStatus>;

export const refundStatusValues = ["pending", "processed", "failed"] as const;
export const refundStatus = z.enum(refundStatusValues);
export type RefundStatus = z.infer<typeof refundStatus>;

export const refund = z.strictObject({
  id: uuid,
  amountMinor: minorAmount(),
  currency,
  status: refundStatus,
  createdAt: z.string().min(1),
  processedAt: z.string().min(1).nullable(),
});
export type Refund = z.infer<typeof refund>;

export const paymentAttempt = z.strictObject({
  reference: z.string().min(1),
  amountMinor: minorAmount(),
  currency,
  mode: paymentMode,
  status: paymentAttemptStatus,
  createdAt: z.string().min(1),
  paidAt: z.string().min(1).nullable(),
});
export type PaymentAttempt = z.infer<typeof paymentAttempt>;

export const reservationPayments = z.strictObject({
  attempts: z.array(paymentAttempt),
  refunds: z.array(refund),
  paidMinor: minorAmount().nullable(),
  refundedMinor: minorAmount(),
  currency: currency.nullable(),
});
export type ReservationPayments = z.infer<typeof reservationPayments>;
