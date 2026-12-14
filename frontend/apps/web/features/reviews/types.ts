import type { PublicReviewPage } from "@superhost/validation";

/*
 * What the review page's server action sends back to its form. A discriminated union rather than
 * thrown errors, so the client can render the §8.7 sentences without a browser-side API call.
 */

export type ReviewFormState =
  | { status: "published" }
  | { status: "used" }
  | { status: "expired" }
  | { status: "error"; message: string; fields?: Record<string, string> }
  | null;

export type LoadMoreReviewsResult =
  | { ok: true; page: PublicReviewPage }
  | { ok: false; error: string };
