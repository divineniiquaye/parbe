"use server";

import { revalidatePath } from "next/cache";

import { type ActionResult, failure, invalidInput } from "@/lib/action-result";
import { ApiError } from "@/lib/api";
import { actionFailure } from "@/lib/api-errors";
import { orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import { reviewHideInput, type StaffReview, uuid } from "@superhost/validation";

import { type ReviewModeration, reviewRefusalMessage, UNKNOWN_REVIEW_MESSAGE } from "./refusal";

/*
 * Review moderation (api.md §25.1). The dialog posts a JSON `payload`; the action checks the id
 * and the body again before the API sees them. Both writes audit in the API (review.hide,
 * review.unhide) and refresh the list and its property tiles.
 */

function reviewFailure(error: unknown, moderation: ReviewModeration): ActionResult<never> {
  if (!(error instanceof ApiError)) throw error;
  const rule = typeof error.details?.rule === "string" ? error.details.rule : undefined;
  const message = reviewRefusalMessage(error.status, rule, moderation);
  return message ? failure(message) : actionFailure(error);
}

function refreshReviews(): void {
  revalidatePath("/reviews");
}

export async function hideReviewAction(
  reviewId: string,
  _previous: ActionResult<StaffReview> | null,
  formData: FormData,
): Promise<ActionResult<StaffReview>> {
  if (!uuid.safeParse(reviewId).success) return failure(UNKNOWN_REVIEW_MESSAGE);
  const parsed = reviewHideInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidInput(parsed.error);

  try {
    const review = await orgApi<StaffReview>(`/v1/reviews/${reviewId}/hide`, {
      method: "POST",
      body: parsed.data,
    });
    refreshReviews();
    return { ok: true, data: review };
  } catch (error) {
    return reviewFailure(error, "hide");
  }
}

export async function unhideReviewAction(reviewId: string): Promise<ActionResult<StaffReview>> {
  if (!uuid.safeParse(reviewId).success) return failure(UNKNOWN_REVIEW_MESSAGE);

  try {
    const review = await orgApi<StaffReview>(`/v1/reviews/${reviewId}/unhide`, {
      method: "POST",
      body: {},
    });
    refreshReviews();
    return { ok: true, data: review };
  } catch (error) {
    return reviewFailure(error, "unhide");
  }
}
