import { orgApi } from "@/lib/org";
import type {
  NotificationLogDetail,
  NotificationLogEntry,
  NotificationSettings,
  NotificationStats,
  Page,
  ProviderSetting,
} from "@superhost/validation";

import { LOG_PAGE_SIZE, type LogFilters } from "./delivery-log.ts";

export async function listIntegrations(): Promise<ProviderSetting[]> {
  const page = await orgApi<{ data: ProviderSetting[] }>("/v1/integrations");
  return page.data;
}

export function listNotificationLog(
  filters: LogFilters,
  cursor?: string,
): Promise<Page<NotificationLogEntry>> {
  return orgApi<Page<NotificationLogEntry>>("/v1/notifications/log", {
    query: { ...filters, cursor, limit: LOG_PAGE_SIZE },
  });
}

export function getNotificationLogDetail(id: string): Promise<NotificationLogDetail> {
  return orgApi<NotificationLogDetail>(`/v1/notifications/log/${id}`);
}

export function listNotificationSettings(): Promise<NotificationSettings> {
  return orgApi<NotificationSettings>("/v1/notifications/settings");
}

export function getNotificationStats(range: {
  from: string;
  to: string;
}): Promise<NotificationStats> {
  return orgApi<NotificationStats>("/v1/notifications/stats", { query: range });
}
