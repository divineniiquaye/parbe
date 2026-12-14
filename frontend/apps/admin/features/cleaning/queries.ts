import { cache } from "react";

import { ApiError } from "@/lib/api";
import { orgApi } from "@/lib/org";
import type { CleaningTask, Member } from "@superhost/validation";

export interface CleaningFilters {
  from: string;
  to: string;
  propertyId?: string;
  assignee?: string;
}

export async function listCleaningTasks(filters: CleaningFilters): Promise<CleaningTask[]> {
  const page = await orgApi<{ data: CleaningTask[] }>("/v1/cleaning-tasks", {
    query: { ...filters, limit: 100 },
  });
  return page.data;
}

export const getCleaningTask = cache(async (id: string): Promise<CleaningTask | null> => {
  try {
    return await orgApi<CleaningTask>(`/v1/cleaning-tasks/${id}`);
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) return null;
    throw error;
  }
});

export async function listCleaners(): Promise<Member[]> {
  const page = await orgApi<{ data: Member[] }>("/v1/org/members", { query: { role: "cleaner" } });
  return page.data;
}
