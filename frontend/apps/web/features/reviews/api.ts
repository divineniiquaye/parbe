import "server-only";
import type { PublicReviewPage, ReviewLookup, ReviewSubmitValues } from "@superhost/validation";

import { publicApi, publicWrite } from "../../lib/api";
import { reviewLookupRequest, reviewSubmitRequest } from "./requests";

/*
 * The review link's server-only API calls (api.md §25.2, §25.3). `publicApi`/`publicWrite` are the
 * existing `lib/api` helpers: public reads are cached only when asked, and a public POST is never
 * cached. The token arrives from the page (in the body) and leaves in the body; see `requests.ts`.
 */

export async function lookupReview(token: string): Promise<ReviewLookup> {
  const request = reviewLookupRequest(token);
  return publicWrite<ReviewLookup>(request.path, { method: request.method, body: request.body });
}

export async function submitReview(values: ReviewSubmitValues): Promise<void> {
  const request = reviewSubmitRequest(values);
  await publicWrite<{ received: boolean }>(request.path, {
    method: request.method,
    body: request.body,
  });
}

export async function propertyReviews(
  slug: string,
  options: { limit?: number; cursor?: string | null; revalidate?: number } = {},
): Promise<PublicReviewPage> {
  return publicApi<PublicReviewPage>(`/v1/public/properties/${encodeURIComponent(slug)}/reviews`, {
    query: { limit: options.limit, cursor: options.cursor ?? undefined },
    revalidate: options.revalidate,
  });
}
