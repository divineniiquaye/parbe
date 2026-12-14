import { orgApi } from "@/lib/org";
import type { Dashboard, Property } from "@superhost/validation";

export function getDashboard(date: string): Promise<Dashboard> {
  return orgApi<Dashboard>("/v1/dashboard", { query: { date } });
}

export async function hasProperties(): Promise<boolean> {
  const page = await orgApi<{ data: Property[] }>("/v1/properties");
  return page.data.length > 0;
}
