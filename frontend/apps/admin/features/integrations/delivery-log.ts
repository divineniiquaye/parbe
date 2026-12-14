import {
  type DeliveredVia,
  isoDate,
  notificationChannel,
  type NotificationChannel,
  notificationEvent,
  type NotificationEvent,
  type NotificationLogProvider,
  notificationLogProviderValues,
  notificationStatus,
  type NotificationStatus,
} from "@superhost/validation";

import { addDays } from "../../lib/dates.ts";

/*
 * The Delivery log tab (design-tokens.md §9.2, api.md §32.4): its filters, links, labels and the rules that keep a
 * recipient masked. Pure, so the wording and the refusals are tested without a browser.
 */

export interface LogFilters {
  channel?: NotificationChannel;
  status?: NotificationStatus;
  provider?: NotificationLogProvider;
  event?: NotificationEvent;
  from?: string;
  to?: string;
}

export const LOG_SECTION_ID = "delivery-log";

export const LOG_PAGE_SIZE = 25;

const PATH = "/settings/integrations";

type RawParams = Partial<Record<string, string | string[]>>;

function single(value: string | string[] | undefined): string | undefined {
  return typeof value === "string" && value.length > 0 ? value : undefined;
}

export function parseLogFilters(raw: RawParams): LogFilters {
  const filters: LogFilters = {};
  const channel = notificationChannel.safeParse(single(raw.channel));
  if (channel.success) filters.channel = channel.data;
  const status = notificationStatus.safeParse(single(raw.status));
  if (status.success) filters.status = status.data;
  const provider = notificationLogProviderValues.find((value) => value === single(raw.provider));
  if (provider) filters.provider = provider;
  const event = notificationEvent.safeParse(single(raw.event));
  if (event.success) filters.event = event.data;
  const from = isoDate.safeParse(single(raw.from));
  const to = isoDate.safeParse(single(raw.to));
  if (from.success && to.success && from.data < to.data) {
    filters.from = from.data;
    filters.to = to.data;
  }
  return filters;
}

const UUID_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

export function parseLogParam(raw: string | string[] | undefined): string | null {
  const value = single(raw);
  return value !== undefined && UUID_RE.test(value) ? value : null;
}

function filterQuery(filters: LogFilters): URLSearchParams {
  const query = new URLSearchParams({ tab: "delivery-log" });
  if (filters.channel) query.set("channel", filters.channel);
  if (filters.status) query.set("status", filters.status);
  if (filters.provider) query.set("provider", filters.provider);
  if (filters.event) query.set("event", filters.event);
  if (filters.from && filters.to) {
    query.set("from", filters.from);
    query.set("to", filters.to);
  }
  return query;
}

export function logHref(filters: LogFilters): string {
  return `${PATH}?${filterQuery(filters).toString()}#${LOG_SECTION_ID}`;
}

export function logDetailHref(filters: LogFilters, id: string): string {
  const query = filterQuery(filters);
  query.set("log", id);
  return `${PATH}?${query.toString()}#${LOG_SECTION_ID}`;
}

export const LOG_PRESETS = [
  { label: "Today", days: 1 },
  { label: "Last 7 days", days: 7 },
  { label: "Last 30 days", days: 30 },
] as const;

export function logPresetRange(days: number, today: string): { from: string; to: string } {
  return { from: addDays(today, -(days - 1)), to: addDays(today, 1) };
}

export const CHANNEL_LABEL: Record<NotificationChannel, string> = {
  email: "Email",
  sms: "SMS",
  push: "Browser push",
};

export const PROVIDER_LABEL: Record<NotificationLogProvider, string> = {
  plunk: "Plunk",
  appstract_sms: "AppStract",
  onesignal: "OneSignal",
  log: "Log mode",
};

export const EVENT_LABEL: Record<NotificationEvent, string> = {
  "booking.requested": "Booking requested",
  "booking.confirmed": "Booking confirmed",
  "booking.declined": "Booking declined",
  "booking.cancelled": "Booking cancelled",
  "booking.quote_ready": "Extras priced",
  "payment.received": "Payment received",
  "review.requested": "Review requested",
  "chat.reply": "Chat reply",
  "staff.booking_requested": "New booking request, to staff",
  "staff.booking_cancelled": "Booking cancelled, to staff",
  "staff.payment_received": "Payment received, to staff",
  "staff.review_submitted": "New review, to staff",
  "staff.chat_waiting": "Chat waiting, to staff",
  "staff.sms_balance_low": "SMS balance low",
  "staff.sender_id_updated": "Sender ID updated",
};

export type PillTone = "outline" | "sandy" | "ink" | "clay" | "danger" | "muted";

export const STATUS_PILL: Record<NotificationStatus, { label: string; tone: PillTone }> = {
  queued: { label: "QUEUED", tone: "outline" },
  sent: { label: "SENT", tone: "sandy" },
  delivered: { label: "DELIVERED", tone: "ink" },
  undelivered: { label: "UNDELIVERED", tone: "clay" },
  failed: { label: "FAILED", tone: "danger" },
  expired: { label: "NO REPORT", tone: "muted" },
  bounced: { label: "BOUNCED", tone: "danger" },
  suppressed: { label: "OPTED OUT", tone: "muted" },
  logged: { label: "LOGGED", tone: "muted" },
  skipped: { label: "SKIPPED", tone: "muted" },
};

export const VIA_LABEL: Record<DeliveredVia, string> = {
  email: "EMAIL",
  sms: "SMS",
  rcs: "RCS",
  push: "PUSH",
};

export const SOURCE_LABEL: Record<"send" | "webhook" | "reconcile", string> = {
  send: "SEND",
  webhook: "WEBHOOK",
  reconcile: "RECONCILE",
};

const TEMPLATE_LABEL: Record<string, string> = {
  otp_email: "One-time code",
  otp_sms: "One-time code",
  booking_requested_guest: "Request received, to guest",
  booking_requested_staff: "New request, to staff",
  booking_requested_sms: "Request received, to guest",
  booking_confirmed: "Booking confirmed",
  booking_confirmed_sms: "Booking confirmed",
  booking_declined: "Booking declined",
  booking_declined_sms: "Booking declined",
  booking_cancelled: "Booking cancelled",
  staff_invitation: "Staff invitation",
  integration_test: "Connection test",
};

export function templateLabel(template: string): string {
  const known = TEMPLATE_LABEL[template];
  if (known) return known;
  const words = template.replaceAll("_", " ");
  return words.charAt(0).toUpperCase() + words.slice(1);
}

// The API masks every recipient (`b***@ebaarhomes.com`, `+23324***67`); this is a second check, so
// a raw address or number that ever reached the page is replaced by a word, never printed.
export function recipientText(recipient: string): string {
  if (recipient.includes("*")) return recipient;
  if (recipient.includes("@")) return "Hidden";
  if (/\d[\d\s().-]{5,}\d/.test(recipient)) return "Hidden";
  return recipient;
}
