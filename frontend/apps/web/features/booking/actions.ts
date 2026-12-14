"use server";

import { revalidatePath } from "next/cache";
import { redirect } from "next/navigation";

import {
  bookingRequestInput,
  type GuestBooking,
  type PaymentStart,
  type PublicProperty,
  publicQuoteQuery,
  type Quote,
} from "@superhost/validation";

import { ApiError, guestApi, publicApi, ruleOf } from "../../lib/api";
import { contactPhoneFrom } from "./contact-phone";
import {
  type BookingFailure,
  cancelFailureMessage,
  requestFailureMessage,
  type StayRules,
} from "./errors";
import type { BookingFormState, CancelResult, QuoteResult } from "./types";

/*
 * Guest booking writes (api.md §16). The browser calls these server actions only; the Rust API is
 * reached from the server with the caller's Better Auth token (`guestApi`). The request body is
 * validated with `bookingRequestInput`, the same schema the API contract is written against.
 */

function text(formData: FormData, key: string): string {
  const value = formData.get(key);
  return typeof value === "string" ? value : "";
}

function optionalText(formData: FormData, key: string): string | undefined {
  const value = text(formData, key).trim();
  return value.length > 0 ? value : undefined;
}

function retryAfterSeconds(error: ApiError): number | null {
  const value = error.details.retryAfterSeconds;
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

function failureOf(error: ApiError): BookingFailure {
  return {
    status: error.status,
    code: error.code,
    rule: ruleOf(error),
    retryAfterSeconds: retryAfterSeconds(error),
  };
}

function experienceChoicesFrom(formData: FormData): { experienceId: string; note?: string }[] {
  const ids = formData
    .getAll("experienceIds")
    .map((value) => (typeof value === "string" ? value.trim() : ""));
  return ids
    .filter((experienceId) => experienceId.length > 0)
    .map((experienceId) => {
      const note = text(formData, `experienceNote.${experienceId}`).trim();
      return note.length > 0 ? { experienceId, note } : { experienceId };
    });
}

function stayRules(property: PublicProperty): StayRules {
  return {
    minNights: property.minNights,
    maxNights: property.maxNights,
    maxGuests: property.maxGuests,
    kind: property.kind,
  };
}

function fieldMessages(error: ApiError): Record<string, string> | undefined {
  const fields = error.details.fields;
  if (fields === null || typeof fields !== "object" || Array.isArray(fields)) return undefined;
  const out: Record<string, string> = {};
  for (const [key, value] of Object.entries(fields)) {
    if (typeof value === "string" && value.length > 0) out[key] = value;
  }
  return Object.keys(out).length > 0 ? out : undefined;
}

export async function startPaymentAction(
  bookingRef: string,
): Promise<{ error: string } | undefined> {
  if (!bookingRef || bookingRef.length > 40) return { error: "That booking does not exist." };
  let start: PaymentStart;
  try {
    start = await guestApi<PaymentStart>(
      `/v1/guest/bookings/${encodeURIComponent(bookingRef)}/pay`,
      { method: "POST" },
    );
  } catch (error) {
    if (error instanceof ApiError) {
      if (error.status === 503) {
        return {
          error: "Online payment is not available right now. Contact us and we will help.",
        };
      }
      if (error.details.rule === "email_required") {
        return {
          error: "Add an email to your account before paying. Contact us if you need help.",
        };
      }
      return { error: error.message };
    }
    throw error;
  }
  redirect(start.authorizationUrl);
}

export async function createBookingAction(
  _previous: BookingFormState,
  formData: FormData,
): Promise<BookingFormState> {
  if (text(formData, "agreed") !== "on") {
    return {
      error: "Please agree to the house rules before sending your request.",
      fields: { agreed: "Tick the box to agree to the house rules." },
    };
  }

  const experiences = experienceChoicesFrom(formData);
  // The contact phone is E.164 or nothing (design-tokens.md §9.4); a forged value is refused here.
  const contact = contactPhoneFrom(optionalText(formData, "contactPhone"));
  const parsed = bookingRequestInput.safeParse({
    propertySlug: text(formData, "propertySlug"),
    checkIn: text(formData, "checkIn"),
    checkOut: text(formData, "checkOut"),
    startTime: optionalText(formData, "startTime"),
    endTime: optionalText(formData, "endTime"),
    guestCount: Number(text(formData, "guestCount")),
    guestName: text(formData, "guestName"),
    contactPhone: contact.ok ? contact.phone : undefined,
    notes: optionalText(formData, "notes"),
    experiences: experiences.length > 0 ? experiences : undefined,
    idempotencyKey: text(formData, "idempotencyKey"),
  });

  if (!parsed.success || !contact.ok) {
    const fields: Record<string, string> = {};
    if (!contact.ok) fields.contactPhone = contact.message;
    if (!parsed.success) {
      for (const issue of parsed.error.issues) {
        const key = issue.path[0];
        if (typeof key === "string" && fields[key] === undefined) fields[key] = issue.message;
      }
    }
    const first = !contact.ok
      ? contact.message
      : parsed.success
        ? undefined
        : parsed.error.issues[0]?.message;
    return { error: first ?? "Check the details and try again.", fields };
  }

  const data = parsed.data;
  const path = `/v1/public/properties/${encodeURIComponent(data.propertySlug)}`;

  let property: PublicProperty;
  try {
    property = await publicApi<PublicProperty>(path);
  } catch (error) {
    if (error instanceof ApiError) {
      return {
        error: requestFailureMessage(failureOf(error), {
          minNights: 1,
          maxNights: 30,
          maxGuests: 50,
          kind: "apartment",
        }),
      };
    }
    throw error;
  }

  try {
    const booking = await guestApi<GuestBooking>("/v1/guest/bookings", {
      method: "POST",
      body: data,
    });
    revalidatePath("/bookings");
    redirect(`/bookings/${booking.ref}`);
  } catch (error) {
    if (error instanceof ApiError) {
      return {
        error: requestFailureMessage(failureOf(error), stayRules(property)),
        fields: fieldMessages(error),
      };
    }
    // `redirect()` and the 401 redirect from `guestApi` land here and must keep propagating.
    throw error;
  }
}

export async function quoteAction(input: {
  propertySlug: string;
  checkIn: string;
  checkOut: string;
  guests: number;
}): Promise<QuoteResult> {
  const parsed = publicQuoteQuery.safeParse({
    checkIn: input.checkIn,
    checkOut: input.checkOut,
    guests: input.guests,
  });
  if (!parsed.success) {
    return { ok: false, error: "Choose valid dates." };
  }

  try {
    const quote = await publicApi<Quote>(
      `/v1/public/properties/${encodeURIComponent(input.propertySlug)}/quote`,
      {
        query: {
          checkIn: parsed.data.checkIn,
          checkOut: parsed.data.checkOut,
          guests: parsed.data.guests,
        },
      },
    );
    return { ok: true, quote };
  } catch (error) {
    if (error instanceof ApiError) {
      return {
        ok: false,
        error:
          error.status === 404
            ? "That property is no longer available."
            : "We could not check those dates. Try again.",
      };
    }
    throw error;
  }
}

export async function cancelBookingAction(bookingRef: string): Promise<CancelResult> {
  if (!/^[A-Za-z0-9-]{4,24}$/.test(bookingRef)) {
    return { ok: false, error: "That request does not exist." };
  }
  try {
    const booking = await guestApi<GuestBooking>(
      `/v1/guest/bookings/${encodeURIComponent(bookingRef)}/cancel`,
      { method: "POST", body: {} },
    );
    revalidatePath("/bookings");
    revalidatePath(`/bookings/${bookingRef}`);
    return { ok: true, booking };
  } catch (error) {
    if (error instanceof ApiError) {
      return { ok: false, error: cancelFailureMessage(failureOf(error)) };
    }
    throw error;
  }
}
