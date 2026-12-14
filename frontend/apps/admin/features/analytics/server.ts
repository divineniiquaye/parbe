import "server-only";
import { ApiError } from "@/lib/api";
import { orgApi } from "@/lib/org";
import type { AnalyticsRange } from "@superhost/validation";

import { financeMessage, reportMessage } from "./report-message";
import type {
  AnalyticsReports,
  FinanceReport,
  OperationsReport,
  PropertiesReport,
  ReportResult,
  TrafficReport,
} from "./types";

/*
 * The analytics reads (api.md §28, §34), through the server-only lib/api.ts. Each report keeps its
 * own outcome: one refused report shows a sentence inside its tab while the others still render.
 * A 400 is a sentence too — the page never throws because of a date range.
 */

async function report<T>(
  path: string,
  range: AnalyticsRange,
  messageFor: (status: number, message: string) => string = reportMessage,
): Promise<ReportResult<T>> {
  try {
    return {
      kind: "ok",
      report: await orgApi<T>(path, { query: { from: range.from, to: range.to } }),
    };
  } catch (error) {
    // Rethrow anything that is not an API refusal: framework redirects and real bugs must surface.
    if (!(error instanceof ApiError)) throw error;
    return {
      kind: "error",
      message: messageFor(error.status, error.message),
      forbidden: error.status === 403,
    };
  }
}

export async function getAnalyticsReports(range: AnalyticsRange): Promise<AnalyticsReports> {
  const [traffic, properties, finance, operations] = await Promise.all([
    report<TrafficReport>("/v1/analytics/traffic", range),
    report<PropertiesReport>("/v1/analytics/properties", range),
    report<FinanceReport>("/v1/analytics/finance", range, financeMessage),
    report<OperationsReport>("/v1/analytics/operations", range),
  ]);
  return { traffic, properties, finance, operations };
}
