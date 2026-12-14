import { reviewCursor, type ReviewStatus, uuid } from "@superhost/validation";

/*
 * The review list's URL filters (design-tokens.md §8.8, api.md §25.1). Pure functions, so the page
 * stays server-only and the node tests cover the negative cases: a property id that is not a uuid,
 * a rating outside 1..5, an unknown status and a malformed cursor are ignored rather than sent.
 */

export interface ReviewFilters {
  propertyId?: string;
  status?: ReviewStatus;
  rating?: number;
  cursor?: string;
}

function first(value: string | string[] | undefined): string | undefined {
  return Array.isArray(value) ? value[0] : value;
}

export function parseReviewFilters(
  raw: Record<string, string | string[] | undefined>,
): ReviewFilters {
  const filters: ReviewFilters = {};

  const propertyId = first(raw.propertyId);
  if (propertyId !== undefined && uuid.safeParse(propertyId).success) {
    filters.propertyId = propertyId;
  }

  const status = first(raw.status);
  if (status === "published" || status === "hidden") filters.status = status;

  const rating = first(raw.rating);
  if (rating !== undefined && /^[1-5]$/.test(rating)) filters.rating = Number(rating);

  const cursor = first(raw.cursor);
  if (cursor !== undefined && reviewCursor.safeParse(cursor).success) filters.cursor = cursor;

  return filters;
}

export function reviewFilterQuery(filters: ReviewFilters): string {
  const query = new URLSearchParams();
  if (filters.propertyId) query.set("propertyId", filters.propertyId);
  if (filters.status) query.set("status", filters.status);
  if (filters.rating) query.set("rating", String(filters.rating));
  return query.toString();
}

export function nextReviewHref(filters: ReviewFilters, cursor: string): string {
  const query = new URLSearchParams(reviewFilterQuery(filters));
  query.set("cursor", cursor);
  return `/reviews?${query.toString()}`;
}

export function hasReviewFilters(filters: ReviewFilters): boolean {
  return Boolean(filters.propertyId || filters.status || filters.rating);
}
