import type { ExpenseCategory, ExpenseGroup, PropertyKind } from "@superhost/validation";

/*
 * Wire types for the analytics reports (api.md §28, §34). Field names match the API exactly:
 * every count is an integer, every percentage one decimal, and money stays in minor units per
 * currency.
 */

export interface AnalyticsWindow {
  from: string;
  to: string;
  timezone: string;
}

// ---------------------------------------------------------------------------------------------
// Traffic
// ---------------------------------------------------------------------------------------------

export interface TrafficTotals {
  visitors: number;
  pageViews: number;
}

export interface TrafficDay {
  date: string;
  visitors: number;
  pageViews: number;
}

export interface TopPage {
  path: string;
  pageViews: number;
  visitors: number;
}

export interface ReferrerRow {
  host: string | null;
  visitors: number;
}

export interface CountryRow {
  countryCode: string | null;
  visitors: number;
}

export type AnalyticsDevice = "mobile" | "tablet" | "desktop";

export interface DeviceRow {
  device: AnalyticsDevice;
  visitors: number;
}

export interface TrafficReport extends AnalyticsWindow {
  totals: TrafficTotals;
  daily: TrafficDay[];
  topPages: TopPage[];
  referrers: ReferrerRow[];
  countries: CountryRow[];
  devices: DeviceRow[];
}

// ---------------------------------------------------------------------------------------------
// Homes
// ---------------------------------------------------------------------------------------------

export interface PropertyRow {
  propertyId: string;
  name: string;
  kind: PropertyKind;
  published: boolean;
  views: number;
  visitors: number;
  bookingStarts: number;
  requests: number;
  confirmed: number;
  paid: number;
  conversionPercent: number;
}

export interface PropertiesReport extends AnalyticsWindow {
  data: PropertyRow[];
}

// ---------------------------------------------------------------------------------------------
// Finance (api.md §34, data-model.md §13.6). Replaces the Payments tab; every amount is per currency.
// ---------------------------------------------------------------------------------------------

export interface FinanceCurrencyTotals {
  currency: string;
  collectedMinor: number;
  refundedMinor: number;
  netRevenueMinor: number;
  expensesMinor: number;
  expensesByGroup: Record<ExpenseGroup, number>;
  netAfterCostsMinor: number;
  lossesMinor: { refunds: number };
  cancelledAfterPayment: { count: number; paidMinor: number; keptMinor: number };
  missedMinor: number;
  outstandingMinor: number;
  payments: {
    successful: number;
    failed: number;
    abandoned: number;
    pending: number;
    successRatePercent: number | null;
  };
  averageBookingMinor: number | null;
}

export interface FinanceDay {
  date: string;
  currency: string;
  collectedMinor: number;
  refundedMinor: number;
  expensesMinor: number;
}

export interface FinancePropertyRow {
  propertyId: string;
  propertyName: string;
  currency: string;
  collectedMinor: number;
  refundedMinor: number;
  expensesMinor: number;
  netAfterCostsMinor: number;
}

export interface FinanceCategoryRow {
  category: ExpenseCategory;
  group: ExpenseGroup;
  currency: string;
  expensesMinor: number;
}

export interface FinanceReport extends AnalyticsWindow {
  byCurrency: FinanceCurrencyTotals[];
  daily: FinanceDay[];
  byProperty: FinancePropertyRow[];
  byCategory: FinanceCategoryRow[];
}

// ---------------------------------------------------------------------------------------------
// Bookings
// ---------------------------------------------------------------------------------------------

export interface Funnel {
  propertyViews: number;
  bookingStarts: number;
  requests: number;
  confirmed: number;
  paid: number;
  completed: number;
}

export type RequestSource = "website" | "manual" | "ical";

export interface SourceCount {
  source: RequestSource;
  count: number;
}

export interface OccupancySummary {
  bookedNights: number;
  availableNights: number;
  percent: number;
}

export interface RevenueRow {
  currency: string;
  paidMinor: number;
  refundedMinor: number;
  netMinor: number;
}

export interface ReviewSummary {
  submitted: number;
  published: number;
  hidden: number;
  average: number | null;
  requestsSent: number;
}

export interface ChatSummary {
  conversations: number;
  visitorMessages: number;
  staffMessages: number;
  medianFirstReplyMinutes: number | null;
  escalations: number;
}

export interface OperationsReport extends AnalyticsWindow {
  funnel: Funnel;
  requestsBySource: SourceCount[];
  occupancy: OccupancySummary;
  revenue: RevenueRow[];
  reviews: ReviewSummary;
  chat: ChatSummary;
}

// ---------------------------------------------------------------------------------------------

export type ReportResult<T> =
  | { kind: "ok"; report: T }
  | {
      kind: "error";
      message: string;
      forbidden?: boolean;
    };

export interface AnalyticsReports {
  traffic: ReportResult<TrafficReport>;
  properties: ReportResult<PropertiesReport>;
  finance: ReportResult<FinanceReport>;
  operations: ReportResult<OperationsReport>;
}
