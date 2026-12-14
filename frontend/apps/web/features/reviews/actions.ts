"use server";

import {
  publicReviewQuery,
  reviewSubmitInput,
  type ReviewSubmitValues,
} from "@superhost/validation";

import { ApiError, ruleOf } from "../../lib/api";
import { propertyReviews, submitReview } from "./api";
import type { LoadMoreReviewsResult, ReviewFormState } from "./types";

/*
 * The review page's two server actions (AGENTS.md §2.8: the browser never calls the Rust API).
 * The submit action receives the token from the form's hidden input and hands it to the API in the
 * POST body only (api.md §25.2). Nothing here logs a token or a review body.
 */

function fieldMessages(error: ApiError): Record<string, string> | undefined {
  const fields = error.details.fields;
  if (fields === null || typeof fields !== "object" || Array.isArray(fields)) return undefined;
  const out: Record<string, string> = {};
  for (const [key, value] of Object.entries(fields)) {
    if (typeof value === "string" && value.length > 0) out[key] = value;
  }
  return Object.keys(out).length > 0 ? out : undefined;
}

const COULD_NOT_SEND = "We could not send your review. Try again in a moment.";
const LINK_NO_LONGER_VALID =
  "This review link is no longer valid. If you would still like to tell us about your stay, use the contact page.";

function text(formData: FormData, key: string): string {
  const value = formData.get(key);
  return typeof value === "string" ? value : "";
}

export async function submitReviewAction(
  _previous: ReviewFormState,
  formData: FormData,
): Promise<ReviewFormState> {
  const parsed = reviewSubmitInput.safeParse({
    token: text(formData, "token"),
    overall: text(formData, "overall"),
    ratings: {
      cleanliness: text(formData, "ratings.cleanliness"),
      accuracy: text(formData, "ratings.accuracy"),
      communication: text(formData, "ratings.communication"),
      location: text(formData, "ratings.location"),
      value: text(formData, "ratings.value"),
    },
    comment: text(formData, "comment"),
    displayName: text(formData, "displayName"),
  });
  if (!parsed.success) {
    const fields: Record<string, string> = {};
    for (const issue of parsed.error.issues) {
      const key = issue.path.map(String).join(".");
      if (key.length > 0 && fields[key] === undefined) fields[key] = issue.message;
    }
    return {
      status: "error",
      message: parsed.error.issues[0]?.message ?? "Check the details and try again.",
      fields,
    };
  }

  const values: ReviewSubmitValues = parsed.data;
  try {
    await submitReview(values);
    return { status: "published" };
  } catch (error) {
    if (!(error instanceof ApiError)) throw error;
    const rule = error.status === 422 ? ruleOf(error) : "";
    if (rule === "review_link_used" || rule === "already_reviewed") return { status: "used" };
    if (rule === "review_link_expired") return { status: "expired" };
    if (error.status === 404) {
      return { status: "error", message: LINK_NO_LONGER_VALID };
    }
    if (error.status === 400) {
      return {
        status: "error",
        message: "Check the highlighted fields.",
        fields: fieldMessages(error),
      };
    }
    return { status: "error", message: COULD_NOT_SEND };
  }
}

const COULD_NOT_LOAD = "Could not load more reviews. Try again.";

export async function loadMoreReviewsAction(
  slug: string,
  cursor: string,
): Promise<LoadMoreReviewsResult> {
  if (!/^[a-z0-9]+(-[a-z0-9]+)*$/.test(slug)) return { ok: false, error: COULD_NOT_LOAD };
  const query = publicReviewQuery.safeParse({ limit: 10, cursor });
  if (!query.success || !query.data.cursor) return { ok: false, error: COULD_NOT_LOAD };

  try {
    const page = await propertyReviews(slug, { limit: 10, cursor: query.data.cursor });
    return { ok: true, page };
  } catch (error) {
    if (error instanceof ApiError) return { ok: false, error: COULD_NOT_LOAD };
    throw error;
  }
}
