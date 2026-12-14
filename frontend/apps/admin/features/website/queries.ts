import "server-only";
import { cache } from "react";

import { orgApi } from "@/lib/org";
import type { Website } from "@superhost/validation";

export const getWebsite = cache((propertyId: string): Promise<Website> =>
  orgApi<Website>(`/v1/properties/${propertyId}/website`),
);
