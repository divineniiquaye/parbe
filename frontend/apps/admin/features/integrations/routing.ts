import {
  DEFAULT_SMS_COUNTRY_PREFIXES,
  type NotificationSettings,
  type NotificationSettingsInput,
  phoneCountries,
  type RouteName,
  type RoutePreviewAttempt,
  type RoutePreviewBlocked,
  type RouteProvider,
} from "@superhost/validation";

import { isOwner, type StaffRole } from "../../lib/roles.ts";

/*
 * The Routing tab's rules (api.md §32.1 and §32.3, design-tokens.md §9.2): which route has a choice of provider, what
 * the fixed rows say, how the switches depend on each other, the country list and the wording of a route check.
 * Pure, so the rules are tested without a browser. The API decides every route; these only shape the screen.
 */

export const PROVIDER_LABEL: Record<RouteProvider, string> = {
  plunk: "Plunk",
  appstract_sms: "AppStract",
  onesignal: "OneSignal",
};

export type RoutingValues = NotificationSettingsInput;

export function settingsToValues(settings: NotificationSettings): RoutingValues {
  return {
    emailProvider: settings.emailProvider,
    ghanaSmsProvider: settings.ghanaSmsProvider,
    fallbackEnabled: settings.fallbackEnabled,
    internationalSms: {
      enabled: settings.internationalSms.enabled,
      dailyCap: settings.internationalSms.dailyCap,
      countryPrefixes: [...settings.internationalSms.countryPrefixes],
    },
    otp: {
      viaOnesignal: settings.otp.viaOnesignal,
      internationalEnabled: settings.otp.internationalEnabled,
    },
    pushEnabled: settings.pushEnabled,
  };
}

export function isSwitchableRoute(route: RouteName): route is "email" | "ghana_sms" {
  return route === "email" || route === "ghana_sms";
}

export function providerText(route: RouteName, values: RoutingValues): string {
  switch (route) {
    case "email":
      return PROVIDER_LABEL[values.emailProvider];
    case "ghana_sms":
      return PROVIDER_LABEL[values.ghanaSmsProvider];
    case "otp_email":
      return values.otp.viaOnesignal ? "Same as email" : PROVIDER_LABEL.plunk;
    case "otp_ghana_sms":
      return values.otp.viaOnesignal ? "Same as SMS in Ghana" : PROVIDER_LABEL.appstract_sms;
    case "international_sms":
    case "otp_international_sms":
    case "push":
      return PROVIDER_LABEL.onesignal;
  }
}

export function fallbackText(fallback: RouteProvider | null): string {
  return fallback ? PROVIDER_LABEL[fallback] : "Nothing else";
}

export function internationalCodeHelp(values: RoutingValues): string | null {
  const international = values.internationalSms.enabled;
  const viaOneSignal = values.otp.viaOnesignal;
  if (!international && !viaOneSignal) {
    return "Turn on Text messages to other countries and Send sign-in codes through OneSignal first.";
  }
  if (!international) return "Turn on Text messages to other countries first.";
  if (!viaOneSignal) return "Turn on Send sign-in codes through OneSignal first.";
  return null;
}

export function internationalCodesAllowed(values: RoutingValues): boolean {
  return values.internationalSms.enabled && values.otp.viaOnesignal;
}

export type SwitchPath =
  | "fallbackEnabled"
  | "internationalSms.enabled"
  | "otp.viaOnesignal"
  | "otp.internationalEnabled"
  | "pushEnabled";

export function forcedOff(path: SwitchPath, next: boolean): "otp.internationalEnabled" | null {
  const prerequisite = path === "internationalSms.enabled" || path === "otp.viaOnesignal";
  return !next && prerequisite ? "otp.internationalEnabled" : null;
}

export interface CountryOption {
  readonly code: string;
  readonly label: string;
}

let countryOptionsCache: readonly CountryOption[] | undefined;

export function countryOptions(): readonly CountryOption[] {
  countryOptionsCache ??= groupByCode();
  return countryOptionsCache;
}

function groupByCode(): CountryOption[] {
  const names = new Map<string, string[]>();
  for (const country of phoneCountries()) {
    if (country.dial === "+233") continue;
    names.set(country.dial, [...(names.get(country.dial) ?? []), country.name]);
  }
  return [...names]
    .map(([code, countries]) => ({ code, label: `${code} ${countries.join(", ")}` }))
    .toSorted((a, b) => Number(a.code.slice(1)) - Number(b.code.slice(1)));
}

export function countryLabel(code: string): string {
  return countryOptions().find((option) => option.code === code)?.label ?? code;
}

export function oneSignalCountryList(): string[] {
  return [...DEFAULT_SMS_COUNTRY_PREFIXES];
}

export const BLOCKED_SENTENCE: Record<RoutePreviewBlocked, string> = {
  international_off: "Text messages to other countries are off.",
  country_not_allowed: "This country is not in your list.",
  daily_cap: "Today's limit for other countries is reached.",
  provider_off: "No provider for this route is live.",
  otp_international_off: "Sign-in codes to other countries are off.",
  invalid_recipient: "This is not a valid email or phone number.",
};

export const PURPOSE_CHOICES = [
  { value: "message", label: "Message" },
  { value: "otp", label: "Sign-in code" },
] as const;

export function attemptLine(attempt: RoutePreviewAttempt, index: number): string {
  const sender = attempt.sender ? ` (sender ${attempt.sender})` : "";
  return `${index + 1}. ${PROVIDER_LABEL[attempt.provider]}${sender}`;
}

export function canChangeRouting(role: StaffRole): boolean {
  return isOwner(role);
}
