"use server";

import { revalidatePath } from "next/cache";

import { guestPhoneField } from "@/features/auth";
import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { ApiError } from "@/lib/api";
import { actionFailure } from "@/lib/api-errors";
import { orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import {
  type CleaningTask,
  declineBookingInput,
  type Reservation,
  reservationInput,
  reservationPatch,
  type ReviewRequest,
  reviewRequestInput,
  uuid,
} from "@superhost/validation";

import { describeRequestError } from "./request-errors";
import { reviewRequestRefusalMessage, UNKNOWN_STAY_MESSAGE } from "./review-request";

/*
 * Reservation mutations (api.md §6). Each action checks its input shape, calls the API for the
 * active org, and maps errors to a message. The API decides what is allowed.
 */

/*
 * The guest phone is E.164 or empty (NT-06). `reservationInput` alone takes any text, so the actions
 * check the phone too, and a refused value comes back as a field error on `guestPhone`.
 */
const reservationForm = reservationInput.and(guestPhoneField);
const reservationPatchForm = reservationPatch.and(guestPhoneField);

export interface CheckOutResult {
  reservation: Reservation;
  cleaningTask: CleaningTask;
}

export async function checkOutAction(reservationId: string): Promise<ActionResult<CheckOutResult>> {
  if (!uuid.safeParse(reservationId).success) return failure("That reservation does not exist.");
  try {
    const result = await orgApi<CheckOutResult>(`/v1/reservations/${reservationId}/check-out`, {
      method: "POST",
      body: {},
    });
    revalidatePath("/dashboard");
    revalidatePath("/calendar");
    revalidatePath("/reservations");
    revalidatePath("/cleaning");
    return { ok: true, data: result };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function createReservationAction(
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  const parsed = reservationForm.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    const created = await orgApi<Reservation>("/v1/reservations", {
      method: "POST",
      body: parsed.data,
    });
    revalidatePath("/calendar");
    revalidatePath("/reservations");
    revalidatePath("/dashboard");
    return { ok: true, data: { id: created.id } };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function checkInAction(reservationId: string): Promise<ActionResult<Reservation>> {
  if (!uuid.safeParse(reservationId).success) return failure("That reservation does not exist.");
  try {
    const reservation = await orgApi<Reservation>(`/v1/reservations/${reservationId}/check-in`, {
      method: "POST",
      body: {},
    });
    revalidatePath("/reservations");
    revalidatePath(`/reservations/${reservationId}`);
    revalidatePath("/dashboard");
    return { ok: true, data: reservation };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function cancelReservationAction(
  reservationId: string,
): Promise<ActionResult<Reservation>> {
  if (!uuid.safeParse(reservationId).success) return failure("That reservation does not exist.");
  try {
    const reservation = await orgApi<Reservation>(`/v1/reservations/${reservationId}/cancel`, {
      method: "POST",
      body: {},
    });
    revalidatePath("/reservations");
    revalidatePath(`/reservations/${reservationId}`);
    revalidatePath("/calendar");
    return { ok: true, data: reservation };
  } catch (error) {
    return actionFailure(error);
  }
}

export async function updateReservationAction(
  reservationId: string,
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  if (!uuid.safeParse(reservationId).success) return failure("That reservation does not exist.");
  const parsed = reservationPatchForm.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    await orgApi<Reservation>(`/v1/reservations/${reservationId}`, {
      method: "PATCH",
      body: parsed.data,
    });
    revalidatePath("/reservations");
    revalidatePath(`/reservations/${reservationId}`);
    revalidatePath("/calendar");
    return { ok: true, data: { id: reservationId } };
  } catch (error) {
    return actionFailure(error);
  }
}

/*
 * Website requests (api.md §17.1). Confirm and decline are the only answers: a request keeps its
 * hold until staff answer it, and the API refuses both once the hold has passed. The two refusals
 * become plain sentences here so the dialog and the toast never show a machine code.
 */
function bookingFailure(error: unknown): ActionResult<never> {
  if (!(error instanceof ApiError)) throw error;
  const message = describeRequestError(error.status, error.details);
  return message ? failure(message) : actionFailure(error);
}

function revalidateRequest(reservationId: string) {
  revalidatePath("/reservations");
  revalidatePath(`/reservations/${reservationId}`);
  revalidatePath("/dashboard");
  revalidatePath("/calendar");
}

export async function confirmReservationAction(
  reservationId: string,
): Promise<ActionResult<Reservation>> {
  if (!uuid.safeParse(reservationId).success) return failure("That request does not exist.");
  try {
    const reservation = await orgApi<Reservation>(`/v1/reservations/${reservationId}/confirm`, {
      method: "POST",
      body: {},
    });
    revalidateRequest(reservationId);
    return { ok: true, data: reservation };
  } catch (error) {
    return bookingFailure(error);
  }
}

export async function requestReviewAction(
  reservationId: string,
  _previous: ActionResult<ReviewRequest> | null,
  formData: FormData,
): Promise<ActionResult<ReviewRequest>> {
  if (!uuid.safeParse(reservationId).success) return failure(UNKNOWN_STAY_MESSAGE);
  const parsed = reviewRequestInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    const body = await orgApi<{ request: ReviewRequest }>(
      `/v1/reservations/${reservationId}/review-requests`,
      { method: "POST", body: parsed.data },
    );
    revalidatePath(`/reservations/${reservationId}`);
    revalidatePath("/dashboard");
    return { ok: true, data: body.request };
  } catch (error) {
    if (!(error instanceof ApiError)) throw error;
    const rule = typeof error.details?.rule === "string" ? error.details.rule : undefined;
    const message = reviewRequestRefusalMessage(error.status, rule);
    return message ? failure(message) : actionFailure(error);
  }
}

export async function declineReservationAction(
  reservationId: string,
  _previous: ActionResult<Reservation> | null,
  formData: FormData,
): Promise<ActionResult<Reservation>> {
  if (!uuid.safeParse(reservationId).success) return failure("That request does not exist.");
  const parsed = declineBookingInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);
  try {
    const reservation = await orgApi<Reservation>(`/v1/reservations/${reservationId}/decline`, {
      method: "POST",
      body: parsed.data,
    });
    revalidateRequest(reservationId);
    return { ok: true, data: reservation };
  } catch (error) {
    return bookingFailure(error);
  }
}
