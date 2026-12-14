import type { BookingStatus, GuestBookingPayment } from "@superhost/validation";

/*
 * How a booking reads to its guest (design-tokens.md §6 "status timeline"; api.md §16). The API's
 * view value `expired` and the `cancelled` + `cancelReason` pair become one plain sentence; the
 * timeline marks the step the stay has reached, or nothing when it ended early.
 */

export interface StatusView {
  step: number;
  sentence: string;
}

export function statusView(input: {
  status: BookingStatus;
  cancelledBy: "guest" | "staff" | "system" | null;
  cancelReason: string;
  paymentStatus?: GuestBookingPayment["status"];
}): StatusView {
  switch (input.status) {
    case "tentative":
      return {
        step: 0,
        sentence: "We have your request. These dates are held for you until we answer it.",
      };
    case "confirmed":
      if (input.paymentStatus === "awaiting_payment") {
        return {
          step: 1,
          sentence: "Your stay is confirmed. Pay the total below to secure it.",
        };
      }
      if (input.paymentStatus === "paid") {
        return {
          step: 1,
          sentence: "Your stay is confirmed and paid. We will see you then.",
        };
      }
      return { step: 1, sentence: "Your stay is confirmed." };
    case "checked_in":
      return { step: 2, sentence: "You are staying with us. Call us if anything is not right." };
    case "checked_out":
      return { step: 3, sentence: "Your stay is complete. Thank you for staying with us." };
    case "expired":
      return {
        step: -1,
        sentence: "This request has already expired. Send a new request for other dates.",
      };
    case "cancelled":
      if (input.cancelledBy === "guest") {
        return { step: -1, sentence: "You cancelled this request." };
      }
      if (input.cancelledBy === "staff") {
        return {
          step: -1,
          sentence: input.cancelReason.trim()
            ? `We could not confirm this request: ${input.cancelReason.trim()}`
            : "We could not confirm this request.",
        };
      }
      if (input.cancelReason === "hold_expired") {
        return {
          step: -1,
          sentence:
            "This request expired before we could confirm it. Send a new request for other dates.",
        };
      }
      return { step: -1, sentence: "This request was cancelled." };
  }
}
