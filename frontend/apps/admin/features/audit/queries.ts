import { orgApi } from "@/lib/org";
import type { AuditEntry, Page } from "@superhost/validation";

export interface AuditFilters {
  entityType?: string;
  cursor?: string;
}

export function listAudit(filters: AuditFilters): Promise<Page<AuditEntry>> {
  return orgApi<Page<AuditEntry>>("/v1/audit", { query: { ...filters, limit: 50 } });
}
