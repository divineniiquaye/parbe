import { orgApi } from "@/lib/org";
import type { Page, ReviewSummary, StaffReview } from "@superhost/validation";

import type { ReviewFilters } from "./filters";

/*
 * Server-side review reads (api.md §25.1). The page imports them through ./server; client
 * components never do. The API checks the role again on every request.
 */

export function listReviews(filters: ReviewFilters): Promise<Page<StaffReview>> {
  return orgApi<Page<StaffReview>>("/v1/reviews", {
    query: {
      propertyId: filters.propertyId,
      status: filters.status,
      rating: filters.rating,
      cursor: filters.cursor,
      limit: 50,
    },
  });
}

export async function reviewSummary(): Promise<ReviewSummary[]> {
  const body = await orgApi<{ data: ReviewSummary[] }>("/v1/reviews/summary");
  return body.data;
}
