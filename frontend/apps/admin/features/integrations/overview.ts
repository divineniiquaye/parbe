import type {
  CostAmount,
  NotificationStats,
  RouteName,
  RouteProblem,
  RouteProvider,
  RouteStatus,
} from "@superhost/validation";

import { addDays } from "../../lib/dates.ts";
import { formatMoney } from "../../lib/money.ts";

/*
 * The Overview tab's rules (design-tokens.md §9.2): the route labels, the problem sentences (fixed text, in the API's
 * order), the seven-day counts and the cost lines. Pure, so the arithmetic and the wording are tested without a browser.
 */

export const ROUTE_LABEL: Record<RouteName, string> = {
  email: "Email",
  otp_email: "Sign-in codes by email",
  ghana_sms: "SMS in Ghana",
  otp_ghana_sms: "Sign-in codes by SMS in Ghana",
  international_sms: "SMS and RCS to other countries",
  otp_international_sms: "Sign-in codes to other countries",
  push: "Browser push",
};

export const PROBLEM_SENTENCE: Record<RouteProblem, string> = {
  plunk_not_live: "Plunk is not live.",
  appstract_not_live: "AppStract is not live.",
  onesignal_not_live: "OneSignal is not live.",
  onesignal_email_sender_missing: "Add a OneSignal sender email.",
  onesignal_sms_sender_missing: "Add a OneSignal SMS sender.",
  onesignal_ghana_unsupported: "OneSignal does not list Ghana for SMS. Messages may fail.",
  international_off: "Text messages to other countries are off.",
  otp_via_onesignal_off: "Sign-in codes do not use OneSignal.",
  push_off: "Browser push is off.",
  admin_app_missing: "Staff push needs the admin OneSignal app.",
};

// The problem sentences of one route.
// A problem outside the fixed set is left out, never printed raw.
export function problemSentences(route: RouteStatus): string[] {
  return route.problems.flatMap((problem) => {
    const sentence = PROBLEM_SENTENCE[problem];
    return sentence ? [sentence] : [];
  });
}

export const EFFECTIVE_LABEL: Record<RouteProvider, string> = {
  plunk: "PLUNK",
  appstract_sms: "APPSTRACT",
  onesignal: "ONESIGNAL",
};

export type EffectiveTone = "provider" | "log" | "off";

export function effectiveTone(effective: RouteStatus["effective"]): EffectiveTone {
  if (effective === "off") return "off";
  if (effective === "log") return "log";
  return "provider";
}

export function statsRange(today: string): { from: string; to: string } {
  return { from: addDays(today, -6), to: addDays(today, 1) };
}

export interface DeliveryTiles {
  sent: number;
  pending: number;
  final: number;
  delivered: number;
  percent: string | null;
  notDelivered: number;
  costs: CostAmount[];
}

export function deliveryTiles(stats: NotificationStats): DeliveryTiles {
  let sent = 0;
  let pending = 0;
  let final = 0;
  let delivered = 0;
  let notDelivered = 0;
  const costs = new Map<string, number>();
  for (const row of stats.byChannel) {
    sent += row.total - row.skipped;
    pending += row.pending;
    final += row.delivered + row.failed + row.suppressed;
    delivered += row.delivered;
    notDelivered += row.failed;
    for (const cost of row.cost) {
      costs.set(cost.currency, (costs.get(cost.currency) ?? 0) + cost.amountMinor);
    }
  }
  return {
    sent,
    pending,
    final,
    delivered,
    percent: final === 0 ? null : ((delivered / final) * 100).toFixed(1),
    notDelivered,
    costs: [...costs].map(([currency, amountMinor]) => ({ currency, amountMinor })),
  };
}

export function costLines(costs: readonly CostAmount[]): string[] {
  if (costs.length === 0) return [formatMoney(0, "GHS")];
  return costs.map((cost) => formatMoney(cost.amountMinor, cost.currency));
}

export function lastEventText(lastReceivedAt: string | null, now: Date, timeZone: string): string {
  if (lastReceivedAt === null) return "No events yet";
  const received = new Date(lastReceivedAt);
  const minutes = Math.round((now.getTime() - received.getTime()) / 60_000);
  if (minutes < 1) return "Just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  return new Intl.DateTimeFormat("en-GB", {
    timeZone,
    day: "numeric",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  }).format(received);
}

export function providerStateLine(
  state: "active" | "disabled" | "error" | "not_configured",
): string {
  switch (state) {
    case "active":
      return "Live. Messages are sent.";
    case "disabled":
      return "Log mode. Messages are recorded, not sent.";
    case "error":
      return "Marked as failing. Send a test to see why.";
    case "not_configured":
      return "Not configured. Save an API key under Providers.";
  }
}
