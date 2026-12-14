"use server";

import { revalidatePath } from "next/cache";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { ApiError } from "@/lib/api";
import { actionFailure } from "@/lib/api-errors";
import { orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import { uuid } from "@superhost/validation";

import { experienceBodySchema } from "./form";
import {
  FIXED_PRICE_MESSAGE,
  NOT_CONFIRMED_MESSAGE,
  PAYMENT_STARTED_MESSAGE,
  quoteInputSchema,
} from "./quote";
import type { Experience } from "./types";

/*
 * Experience mutations (api.md §31.2, §31.4). Each action checks its body shape, calls the API for
 * the active org and maps the refusals to a sentence. There is no delete route: an experience is
 * deactivated by editing `active`.
 */

const EXISTS_MESSAGE = "An experience with that title already exists.";
const INVALID_EXPERIENCE = "That experience does not exist.";

function experienceFailure(error: unknown): ActionResult<never> {
  if (!(error instanceof ApiError)) throw error;
  if (error.status === 409 && error.code === "experience_exists") return failure(EXISTS_MESSAGE);
  return actionFailure(error);
}

function quoteFailure(error: unknown): ActionResult<never> {
  if (!(error instanceof ApiError)) throw error;
  if (error.status === 409 && error.code === "payment_started") {
    return failure(PAYMENT_STARTED_MESSAGE);
  }
  if (error.status === 422) {
    const rule = typeof error.details?.rule === "string" ? error.details.rule : "";
    if (rule === "experience_not_dynamic") return failure(FIXED_PRICE_MESSAGE);
    if (rule === "invalid_transition") return failure(NOT_CONFIRMED_MESSAGE);
  }
  return actionFailure(error);
}

export async function createExperienceAction(
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  const parsed = experienceBodySchema.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    const created = await orgApi<Experience>("/v1/experiences", {
      method: "POST",
      body: parsed.data,
    });
    revalidatePath("/experiences");
    return { ok: true, data: { id: created.id } };
  } catch (error) {
    return experienceFailure(error);
  }
}

export async function updateExperienceAction(
  id: string,
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  if (!uuid.safeParse(id).success) return failure(INVALID_EXPERIENCE);
  const parsed = experienceBodySchema.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    await orgApi<Experience>(`/v1/experiences/${id}`, {
      method: "PATCH",
      body: parsed.data,
    });
    revalidatePath("/experiences");
    return { ok: true, data: { id } };
  } catch (error) {
    return experienceFailure(error);
  }
}

export async function quoteExperienceAction(
  reservationId: string,
  addonId: string,
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  if (!uuid.safeParse(reservationId).success || !uuid.safeParse(addonId).success) {
    return failure("That experience is no longer on this reservation.");
  }
  const parsed = quoteInputSchema.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    await orgApi(`/v1/reservations/${reservationId}/experiences/${addonId}`, {
      method: "PATCH",
      body: parsed.data,
    });
    revalidatePath("/reservations");
    revalidatePath(`/reservations/${reservationId}`);
    return { ok: true, data: { id: addonId } };
  } catch (error) {
    return quoteFailure(error);
  }
}
