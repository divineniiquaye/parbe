import { cache } from "react";

import { ApiError } from "@/lib/api";
import { orgApi } from "@/lib/org";
import type { Page } from "@superhost/validation";

import type { GuestDetail, GuestLookup, GuestSort, GuestStatusFilter, GuestSummary } from "./types";

export interface GuestFilters {
  q?: string;
  status?: GuestStatusFilter;
  sort?: GuestSort;
  cursor?: string;
}

export function listGuests(filters: GuestFilters): Promise<Page<GuestSummary>> {
  return orgApi<Page<GuestSummary>>("/v1/guests", {
    query: { ...filters, limit: 50 },
  });
}

export const lookupGuest = cache(async (key: string): Promise<GuestLookup> => {
  try {
    return { kind: "found", guest: await orgApi<GuestDetail>(`/v1/guests/${key}`) };
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) return { kind: "missing" };
    if (error instanceof ApiError && error.status === 403) return { kind: "forbidden" };
    throw error;
  }
});
