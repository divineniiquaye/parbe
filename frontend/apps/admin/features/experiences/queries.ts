import "server-only";
import { orgApi } from "@/lib/org";

import type { Experience } from "./types";

export async function listExperiences(): Promise<Experience[]> {
  const page = await orgApi<{ data: Experience[] }>("/v1/experiences");
  return page.data;
}
