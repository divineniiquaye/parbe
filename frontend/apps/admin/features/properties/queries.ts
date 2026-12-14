import { cache } from "react";

import { ApiError } from "@/lib/api";
import { orgApi } from "@/lib/org";
import type { ChecklistItem, Listing, Property, Ticket } from "@superhost/validation";

export function listProperties(includeArchived: boolean): Promise<{ data: Property[] }> {
  return orgApi<{ data: Property[] }>("/v1/properties", {
    query: { includeArchived: includeArchived ? "true" : undefined },
  });
}

export const getProperty = cache(async (id: string): Promise<Property | null> => {
  try {
    return await orgApi<Property>(`/v1/properties/${id}`);
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) return null;
    throw error;
  }
});

export async function getChecklist(id: string): Promise<ChecklistItem[]> {
  const page = await orgApi<{ data: ChecklistItem[] }>(`/v1/properties/${id}/checklist`);
  return page.data;
}

export async function listListingsFor(propertyId: string): Promise<Listing[]> {
  const page = await orgApi<{ data: Listing[] }>("/v1/listings", { query: { propertyId } });
  return page.data;
}

export async function listTicketsFor(propertyId: string): Promise<Ticket[] | null> {
  try {
    const page = await orgApi<{ data: Ticket[] }>("/v1/maintenance-tickets", {
      query: { propertyId, limit: 20 },
    });
    return page.data;
  } catch (error) {
    if (error instanceof ApiError) return null;
    throw error;
  }
}
