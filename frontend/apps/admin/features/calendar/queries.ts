import { orgApi } from "@/lib/org";
import type { Timeline } from "@superhost/validation";

export function getTimeline(propertyIds: string[], from: string, to: string): Promise<Timeline> {
  const query = new URLSearchParams({ from, to });
  for (const id of propertyIds) query.append("propertyId", id);
  return orgApi<Timeline>(`/v1/availability/timeline?${query.toString()}`);
}
