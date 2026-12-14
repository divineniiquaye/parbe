import type {
  IntegrationProvider,
  NotificationChannel,
  PaystackMode,
  ProviderSetting,
} from "@superhost/validation";

import { canManage, isOwner, type StaffRole } from "../../lib/roles.ts";

/*
 * What each provider card shows and what it sends (api.md §18 and §32.2, providers.md §2.2, §4.3, §11.1). Pure
 * functions, so the rules can be tested without a browser. Nothing here ever holds a stored secret: the API returns
 * only the last four characters, and a new key lives in the form until the save action has it.
 */

export type ConfigKey = "fromEmail" | "fromName" | "replyTo" | "senderId";

export interface ConfigField {
  key: ConfigKey;
  label: string;
  type: "email" | "text";
  placeholder: string;
  hint: string;
  maxLength: number;
}

export interface ProviderMeta {
  name: string;
  role: string;
  purpose: string;
  fields: readonly ConfigField[];
  required?: ConfigKey;
}

export const PROVIDER_META: Record<IntegrationProvider, ProviderMeta> = {
  plunk: {
    name: "Plunk",
    role: "Email",
    purpose: "Sign-in codes, booking emails and staff invitations.",
    required: "fromEmail",
    fields: [
      {
        key: "fromEmail",
        label: "From email",
        type: "email",
        placeholder: "e.g. bookings@ebaarhomes.com",
        hint: "Needed to switch email on. Its domain must be verified in Plunk.",
        maxLength: 254,
      },
      {
        key: "fromName",
        label: "From name",
        type: "text",
        placeholder: "e.g. Ebaar Homes",
        hint: "Left blank, it is Ebaar Homes.",
        maxLength: 100,
      },
      {
        key: "replyTo",
        label: "Reply-to email",
        type: "email",
        placeholder: "e.g. name@example.com",
        hint: "Optional.",
        maxLength: 254,
      },
    ],
  },
  appstract_sms: {
    name: "AppStract SMS",
    role: "SMS in Ghana",
    purpose: "Sign-in codes and booking confirmations to Ghana mobile numbers.",
    required: "senderId",
    fields: [
      {
        key: "senderId",
        label: "Sender ID",
        type: "text",
        placeholder: "e.g. EbaarHomes",
        hint: "Needed to switch SMS on. 1 to 11 letters or digits, approved by AppStract, sent exactly as typed.",
        maxLength: 11,
      },
    ],
  },
  onesignal: {
    name: "OneSignal",
    role: "Email, SMS and RCS, browser push",
    purpose:
      "Sends through OneSignal when the routing switches say so: email, text messages outside Ghana and browser push.",
    fields: [],
  },
  paystack: {
    name: "Paystack",
    role: "Payments",
    purpose:
      "Card and mobile money payments for confirmed bookings. In Paystack, set the webhook to https://api.ebaarhomes.com/v1/public/webhooks/paystack.",
    fields: [],
  },
};

// The public addresses of the delivery webhooks (api.md §32.5).
// Shown, never a secret.
export const WEBHOOK_URL: Partial<Record<IntegrationProvider, string>> = {
  appstract_sms: "https://api.ebaarhomes.com/v1/public/webhooks/appstract-sms",
  onesignal: "https://api.ebaarhomes.com/v1/public/webhooks/onesignal",
};

export const WEBHOOK_HELP = {
  appstract_sms:
    "Create a webhook in AppStract for message.sent, message.delivered, message.failed, balance.low and sender_id.updated, then paste its signing secret here.",
};

export const ONESIGNAL_EVENT_BODY =
  '{ "id": "{{ event.id }}", "kind": "{{ event.kind }}", "timestamp": "{{ event.timestamp }}", "messageId": "{{ message.id }}", "subscriptionId": "{{ event.subscription_id }}" }';

export const ONESIGNAL_EVENTS =
  "SMS Delivered, SMS Undelivered, SMS Failed, Email Received, Email Bounced, Email Failed, Email Suppressed, Push Failed, Push Unsubscribed";

export const PROVIDER_ORDER: readonly IntegrationProvider[] = [
  "plunk",
  "appstract_sms",
  "onesignal",
  "paystack",
];

export type TestProvider = Exclude<IntegrationProvider, "paystack">;
export const TEST_PROVIDERS: readonly TestProvider[] = ["plunk", "appstract_sms", "onesignal"];

export type TestChannel = Extract<NotificationChannel, "email" | "sms"> | "push";

export function integrationAccess(role: StaffRole): "edit" | "read" | "forbidden" {
  if (isOwner(role)) return "edit";
  return canManage(role) ? "read" : "forbidden";
}

export function paystackModeOf(setting: ProviderSetting): PaystackMode {
  return setting.config.mode === "live" ? "live" : "test";
}

export function paystackKeyLast4(setting: ProviderSetting, mode: PaystackMode): string | undefined {
  if (mode === "live") return setting.secretLast4.liveApiKey;
  return setting.secretLast4.testApiKey ?? setting.secretLast4.apiKey;
}

export function paystackModeNote(setting: ProviderSetting): string {
  return paystackModeOf(setting) === "live"
    ? "Live mode — payments use the live key and real charges apply."
    : "Test mode — payments use the test key. No real money moves.";
}

// Whether a key is saved for the provider (for Paystack, either mode).
// Never reads a key value.
export function hasStoredKey(setting: ProviderSetting): boolean {
  if (setting.provider === "paystack") {
    return Boolean(
      setting.secretLast4.testApiKey ??
      setting.secretLast4.liveApiKey ??
      setting.secretLast4.apiKey,
    );
  }
  return Boolean(setting.secretLast4.apiKey);
}

export function pillStatus(
  setting: ProviderSetting,
): "active" | "disabled" | "error" | "not_configured" {
  if (setting.status === "error") return "error";
  if (setting.status === "not_configured" || !hasStoredKey(setting)) return "not_configured";
  return setting.mode === "live" ? "active" : "disabled";
}

export function modeNote(setting: ProviderSetting): string | null {
  if (setting.provider === "paystack") return null;
  if (pillStatus(setting) === "not_configured") {
    return "Not configured. Until a key is saved, messages are recorded, not sent.";
  }
  if (setting.mode === "live") return null;
  const base = "Log mode — messages are recorded, not sent.";
  if (setting.status === "active") {
    return `${base} This provider is switched on, but the API cannot use it. Replace the API key, or check the API's encryption key.`;
  }
  if (setting.status === "error") {
    return `${base} The provider is marked as failing. Check the key and send a test.`;
  }
  return base;
}

export function storedKeyLabel(last4: string | undefined): string | null {
  return last4 ? `•••• ${last4}` : null;
}

export function testBlocker(setting: ProviderSetting, channel?: TestChannel): string | null {
  if (setting.provider === "paystack") {
    const mode = paystackModeOf(setting);
    if (!paystackKeyLast4(setting, mode)) {
      return mode === "live"
        ? "Save the live key before testing live mode."
        : "Save the test key before testing test mode.";
    }
    return null;
  }
  if (setting.provider === "onesignal") return oneSignalTestBlocker(setting, channel ?? "email");
  if (!setting.secretLast4.apiKey) return "Save an API key before sending a test.";
  const meta = PROVIDER_META[setting.provider];
  if (meta.required && !setting.config[meta.required]) {
    const field = meta.fields.find((entry) => entry.key === meta.required);
    return `Save the ${field?.label ?? meta.required} before sending a test.`;
  }
  return null;
}

function oneSignalTestBlocker(setting: ProviderSetting, channel: TestChannel): string | null {
  if (channel === "push") {
    return setting.config.adminAppId && setting.secretLast4.adminApiKey
      ? null
      : "Save the Admin App ID and key before sending a push test.";
  }
  if (!setting.secretLast4.apiKey) return "Save an API key before sending a test.";
  if (!setting.config.appId) return "Save the App ID before sending a test.";
  if (channel === "email" && !setting.config.emailFromAddress) {
    return "Save the email From address before sending a test.";
  }
  if (channel === "sms" && !setting.config.smsFrom) {
    return "Save the SMS sender before sending a test.";
  }
  return null;
}

export interface TestTarget {
  provider: TestProvider;
  setting: ProviderSetting;
}

export function testTargets(settings: readonly ProviderSetting[]): TestTarget[] {
  const byProvider = new Map(settings.map((setting) => [setting.provider, setting]));
  return TEST_PROVIDERS.flatMap((provider) => {
    const setting = byProvider.get(provider);
    return setting && hasStoredKey(setting) ? [{ provider, setting }] : [];
  });
}

/* ---- the PUT bodies ---- */

export interface SettingFormValues {
  config: Partial<Record<ConfigKey, string>>;
  apiKey: string;
  webhookSecret?: string;
  enabled: boolean;
}

export function settingBody(provider: IntegrationProvider, values: SettingFormValues) {
  const config = Object.fromEntries(
    PROVIDER_META[provider].fields.map(({ key }) => [key, values.config[key]?.trim() || null]),
  );
  const secrets = Object.fromEntries(
    Object.entries({ apiKey: values.apiKey, webhookSecret: values.webhookSecret ?? "" })
      .map(([key, value]) => [key, value.trim()] as const)
      .filter(([, value]) => value !== ""),
  );
  return {
    config,
    ...(Object.keys(secrets).length > 0 ? { secrets } : {}),
    enabled: values.enabled,
  };
}

export const ONESIGNAL_CONFIG_KEYS = [
  "appId",
  "adminAppId",
  "emailFromAddress",
  "emailFromName",
  "emailReplyTo",
  "smsFrom",
  "smsFromOtp",
] as const;
export type OneSignalConfigKey = (typeof ONESIGNAL_CONFIG_KEYS)[number];

export interface OneSignalFormValues {
  config: Record<OneSignalConfigKey, string>;
  apiKey: string;
  adminApiKey: string;
  eventStreamToken: string;
  enabled: boolean;
}

export function oneSignalBody(values: OneSignalFormValues) {
  const config = Object.fromEntries(
    ONESIGNAL_CONFIG_KEYS.map((key) => [key, values.config[key].trim() || null]),
  );
  const secrets = Object.fromEntries(
    Object.entries({
      apiKey: values.apiKey,
      adminApiKey: values.adminApiKey,
      eventStreamToken: values.eventStreamToken,
    })
      .map(([key, value]) => [key, value.trim()] as const)
      .filter(([, value]) => value !== ""),
  );
  return {
    config,
    ...(Object.keys(secrets).length > 0 ? { secrets } : {}),
    enabled: values.enabled,
  };
}

// Never a key: the route reads the stored settings itself.
export function testBody(
  provider: TestProvider,
  channel: TestChannel,
  to: string,
): { to: string } | { channel: "email" | "sms"; to: string } | { channel: "push" } {
  if (provider !== "onesignal") return { to: to.trim() };
  if (channel === "push") return { channel: "push" };
  return { channel, to: to.trim() };
}

// A stream token for OneSignal's Event Stream header: 32 random bytes, base64url without padding
// (43 characters).
// `crypto.getRandomValues` only; the token is shown once, before save, and then never again.
export function createStreamToken(
  source: Pick<Crypto, "getRandomValues"> = globalThis.crypto,
): string {
  const bytes = new Uint8Array(32);
  source.getRandomValues(bytes);
  let binary = "";
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
}

export function orderedSettings(settings: readonly ProviderSetting[]): ProviderSetting[] {
  return PROVIDER_ORDER.map(
    (provider) =>
      settings.find((setting) => setting.provider === provider) ?? {
        provider,
        status: "not_configured",
        mode: "log",
        config: {},
        secretLast4: {},
        webhook: null,
        lastTestedAt: null,
        lastTestError: null,
        updatedAt: null,
        updatedBy: null,
      },
  );
}
