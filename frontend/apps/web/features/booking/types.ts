import type { GuestBooking, Quote } from "@superhost/validation";

export type BookingFormState = {
  error: string;
  fields?: Record<string, string>;
} | null;

export type QuoteResult = { ok: true; quote: Quote } | { ok: false; error: string };

export type CancelResult = { ok: true; booking: GuestBooking } | { ok: false; error: string };
