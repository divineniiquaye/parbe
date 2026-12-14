import { cache } from "react";

import { ApiError } from "@/lib/api";
import { orgApi } from "@/lib/org";
import type { Listing } from "@superhost/validation";

export async function listListings(propertyId?: string): Promise<Listing[]> {
  const page = await orgApi<{ data: Listing[] }>("/v1/listings", { query: { propertyId } });
  return page.data;
}

export const getListing = cache(async (id: string): Promise<Listing | null> => {
  try {
    return await orgApi<Listing>(`/v1/listings/${id}`);
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) return null;
    throw error;
  }
});
