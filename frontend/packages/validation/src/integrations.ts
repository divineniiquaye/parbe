import { z } from "zod";

import { email, isoDate, pageQuery, uuid } from "./common.ts";
import type { InviteResult } from "./org.ts";

/*
 * Integrations and the notification log (api.md §18), the provider fields of providers.md §2.2 and
 * §4.3, and the invitation email status of api.md §3. The API trims text values and reads a blank
 * one as absent, so these schemas trim too. No message here ever repeats the value it rejects: one
 * of these fields is a provider secret.
 */

export const integrationProviderValues = [
  "plunk",
  "appstract_sms",
  "onesignal",
  "paystack",
] as const;
export const integrationProvider = z.enum(integrationProviderValues);
export type IntegrationProvider = z.infer<typeof integrationProvider>;

export const providerStatusValues = ["active", "disabled", "error", "not_configured"] as const;
export type ProviderStatus = (typeof providerStatusValues)[number];

export const providerModeValues = ["live", "log"] as const;
export type ProviderMode = (typeof providerModeValues)[number];

export const notificationChannelValues = ["email", "sms", "push"] as const;
export const notificationChannel = z.enum(notificationChannelValues);
export type NotificationChannel = z.infer<typeof notificationChannel>;

export const notificationStatusValues = [
  "queued",
  "sent",
  "delivered",
  "undelivered",
  "failed",
  "expired",
  "bounced",
  "suppressed",
  "logged",
  "skipped",
] as const;
export const notificationStatus = z.enum(notificationStatusValues);
export type NotificationStatus = z.infer<typeof notificationStatus>;

export const API_KEY_MIN_LENGTH = 8;
export const API_KEY_MAX_LENGTH = 512;
export const FROM_NAME_MAX_LENGTH = 100;
export const SENDER_ID_MAX_LENGTH = 11;

const CONTROL_RE = /\p{Cc}/u;
const SENDER_ID_RE = /^[A-Za-z0-9]{1,11}$/;
const GHANA_MOBILE_RE = /^(?:\+233|233|0)([25]\d{8})$/;

const trimmedEmail = z.string().trim().pipe(email);

export const plunkConfigInput = z.strictObject({
  fromEmail: trimmedEmail.nullable().optional(),
  fromName: z
    .string()
    .trim()
    .max(FROM_NAME_MAX_LENGTH, "must be at most 100 characters")
    .refine((value) => !CONTROL_RE.test(value), "must not contain control characters")
    .nullable()
    .optional(),
  replyTo: trimmedEmail.nullable().optional(),
});

export const appstractConfigInput = z.strictObject({
  senderId: z
    .string()
    .trim()
    .regex(SENDER_ID_RE, "must be 1 to 11 letters or digits")
    .nullable()
    .optional(),
});

export const providerSecretsInput = z.strictObject({
  apiKey: z
    .string()
    .trim()
    .min(API_KEY_MIN_LENGTH, "must be 8 to 512 characters")
    .max(API_KEY_MAX_LENGTH, "must be 8 to 512 characters")
    .optional(),
});

const WEBHOOK_SECRET_RE = /^whsec_[A-Za-z0-9_]{16,200}$/;

export const appstractSecretsInput = providerSecretsInput.extend({
  webhookSecret: z
    .string()
    .trim()
    .regex(WEBHOOK_SECRET_RE, "must be whsec_ followed by 16 to 200 letters, digits or _")
    .optional(),
});

export const plunkSettingInput = z
  .strictObject({
    config: plunkConfigInput,
    secrets: providerSecretsInput.optional(),
    enabled: z.boolean(),
  })
  .refine((value) => !value.enabled || Boolean(value.config.fromEmail), {
    path: ["config", "fromEmail"],
    message: "is required to enable this provider",
  });

export const appstractSettingInput = z
  .strictObject({
    config: appstractConfigInput,
    secrets: appstractSecretsInput.optional(),
    enabled: z.boolean(),
  })
  .refine((value) => !value.enabled || Boolean(value.config.senderId), {
    path: ["config", "senderId"],
    message: "is required to enable this provider",
  });

/* ---- OneSignal (api.md §32.2, providers.md §11.1) ---- */

export const ONESIGNAL_API_KEY_PREFIX = "os_v2_app_";
const ONESIGNAL_SENDER_RE = /^(?:MG[0-9a-f]{32}|\+[1-9]\d{7,14})$/;
const EVENT_STREAM_TOKEN_RE = /^[A-Za-z0-9_-]{32,200}$/;
const E164_RE = /^\+[1-9]\d{7,14}$/;

const oneSignalUuid = z.uuid("must be a UUID");

const oneSignalSender = z
  .string()
  .trim()
  .regex(ONESIGNAL_SENDER_RE, "must be a OneSignal messaging service id (MG…) or an E.164 number");

const oneSignalApiKey = z
  .string()
  .trim()
  .refine((value) => value.startsWith(ONESIGNAL_API_KEY_PREFIX), "must start with os_v2_app_")
  .min(20, "must be 20 to 512 characters")
  .max(API_KEY_MAX_LENGTH, "must be 20 to 512 characters");

export const oneSignalConfigInput = z.strictObject({
  appId: oneSignalUuid.nullable().optional(),
  adminAppId: oneSignalUuid.nullable().optional(),
  emailFromAddress: trimmedEmail.nullable().optional(),
  emailFromName: z
    .string()
    .trim()
    .min(1, "must be 1 to 100 characters")
    .max(FROM_NAME_MAX_LENGTH, "must be 1 to 100 characters")
    .refine((value) => !CONTROL_RE.test(value), "must not contain control characters")
    .nullable()
    .optional(),
  emailReplyTo: trimmedEmail.nullable().optional(),
  smsFrom: oneSignalSender.nullable().optional(),
  smsFromOtp: oneSignalSender.nullable().optional(),
});

export const oneSignalSecretsInput = z.strictObject({
  apiKey: oneSignalApiKey.optional(),
  adminApiKey: oneSignalApiKey.optional(),
  eventStreamToken: z
    .string()
    .trim()
    .regex(EVENT_STREAM_TOKEN_RE, "must be 32 to 200 characters of letters, digits, _ and -")
    .optional(),
});

export const oneSignalSettingInput = z
  .strictObject({
    config: oneSignalConfigInput,
    secrets: oneSignalSecretsInput.optional(),
    enabled: z.boolean(),
  })
  .refine((value) => !value.enabled || Boolean(value.config.appId), {
    path: ["config", "appId"],
    message: "is required to enable this provider",
  });

export const paystackModeValues = ["test", "live"] as const;
export const paystackMode = z.enum(paystackModeValues);
export type PaystackMode = z.infer<typeof paystackMode>;

export const paystackConfigInput = z.strictObject({
  mode: paystackMode.optional(),
});

const paystackKey = (prefix: "sk_test_" | "sk_live_") =>
  z
    .string()
    .trim()
    .min(API_KEY_MIN_LENGTH, "must be 8 to 512 characters")
    .max(API_KEY_MAX_LENGTH, "must be 8 to 512 characters")
    .refine(
      (value) => value.startsWith(prefix) && value.length > prefix.length,
      `must start with ${prefix} and include the key`,
    );

export const paystackSecretsInput = z.strictObject({
  testApiKey: paystackKey("sk_test_").optional(),
  liveApiKey: paystackKey("sk_live_").optional(),
});

export const paystackSettingInput = z.strictObject({
  config: paystackConfigInput,
  secrets: paystackSecretsInput.optional(),
  enabled: z.boolean(),
});

export const providerSettingInput = {
  plunk: plunkSettingInput,
  appstract_sms: appstractSettingInput,
  onesignal: oneSignalSettingInput,
  paystack: paystackSettingInput,
} as const;

export type PlunkSettingInput = z.infer<typeof plunkSettingInput>;
export type AppstractSettingInput = z.infer<typeof appstractSettingInput>;
export type OneSignalSettingInput = z.infer<typeof oneSignalSettingInput>;
export type PaystackSettingInput = z.infer<typeof paystackSettingInput>;

export const plunkTestInput = z.strictObject({ to: trimmedEmail });

export const ghanaMobile = z
  .string()
  .transform((value) => value.replace(/[\s-]/g, ""))
  .pipe(z.string().regex(GHANA_MOBILE_RE, "must be a Ghana mobile number"))
  .transform((value) => value.replace(GHANA_MOBILE_RE, "+233$1"));

export const appstractTestInput = z.strictObject({ to: ghanaMobile });

export const paystackTestInput = z.strictObject({});

export const onesignalTestInput = z.discriminatedUnion("channel", [
  z.strictObject({ channel: z.literal("email"), to: trimmedEmail }),
  z.strictObject({
    channel: z.literal("sms"),
    to: z.string().trim().regex(E164_RE, "must be a phone number in international format"),
  }),
  z.strictObject({ channel: z.literal("push") }),
]);

export type OneSignalTestInput = z.infer<typeof onesignalTestInput>;

export const providerTestInput = {
  plunk: plunkTestInput,
  appstract_sms: appstractTestInput,
  onesignal: onesignalTestInput,
  paystack: paystackTestInput,
} as const;

/* ---- response types ---- */

export interface PlunkConfig {
  fromEmail: string | null;
  fromName: string | null;
  replyTo: string | null;
}

export interface AppstractConfig {
  senderId: string | null;
}

export interface OneSignalConfig {
  appId: string | null;
  adminAppId: string | null;
  emailFromAddress: string | null;
  emailFromName: string | null;
  emailReplyTo: string | null;
  smsFrom: string | null;
  smsFromOtp: string | null;
}

export interface PaystackConfig {
  mode: PaystackMode;
}

export interface WebhookStatus {
  url: string;
  secretSet: boolean;
  lastReceivedAt: string | null;
  lastResult: "processed" | "ignored" | "rejected" | null;
}

export interface ProviderSetting {
  provider: IntegrationProvider;
  status: ProviderStatus;
  mode: ProviderMode;
  config: Partial<PlunkConfig & AppstractConfig & OneSignalConfig & PaystackConfig>;
  secretLast4: {
    apiKey?: string;
    testApiKey?: string;
    liveApiKey?: string;
    adminApiKey?: string;
    eventStreamToken?: string;
    webhookSecret?: string;
  };
  webhook?: WebhookStatus | null;
  lastTestedAt: string | null;
  lastTestError: string | null;
  updatedAt: string | null;
  updatedBy: { userId: string; name: string | null } | null;
}

export interface ProviderTestResult {
  ok: boolean;
  status: NotificationStatus;
  error: string | null;
  logId?: string | null;
}

/* ---- notification routing and stats (api.md §32.1, §32.3, §32.4) ---- */

export const routeValues = [
  "email",
  "otp_email",
  "ghana_sms",
  "otp_ghana_sms",
  "international_sms",
  "otp_international_sms",
  "push",
] as const;
export type RouteName = (typeof routeValues)[number];

export type RouteProvider = "plunk" | "appstract_sms" | "onesignal";

export const routeProblemValues = [
  "plunk_not_live",
  "appstract_not_live",
  "onesignal_not_live",
  "onesignal_email_sender_missing",
  "onesignal_sms_sender_missing",
  "onesignal_ghana_unsupported",
  "international_off",
  "otp_via_onesignal_off",
  "push_off",
  "admin_app_missing",
] as const;
export type RouteProblem = (typeof routeProblemValues)[number];

export interface RouteStatus {
  route: RouteName;
  primary: RouteProvider | null;
  fallback: RouteProvider | null;
  effective: RouteProvider | "log" | "off";
  problems: RouteProblem[];
}

export interface NotificationSettings {
  emailProvider: "plunk" | "onesignal";
  ghanaSmsProvider: "appstract_sms" | "onesignal";
  fallbackEnabled: boolean;
  internationalSms: {
    enabled: boolean;
    dailyCap: number;
    sentToday: number;
    countryPrefixes: string[];
  };
  otp: { viaOnesignal: boolean; internationalEnabled: boolean };
  pushEnabled: boolean;
  routes: RouteStatus[];
  updatedAt: string | null;
  updatedBy: { userId: string; name: string | null } | null;
}

export interface CostAmount {
  currency: string;
  amountMinor: number;
}

export interface ChannelStats {
  channel: NotificationChannel;
  provider: RouteProvider;
  total: number;
  delivered: number;
  failed: number;
  suppressed: number;
  pending: number;
  skipped: number;
  deliveredViaRcs: number;
  deliveredViaSms: number;
  cost: CostAmount[];
}

export interface NotificationStats {
  from: string;
  to: string;
  timezone: string;
  byChannel: ChannelStats[];
}

/* ---- routing settings, route check and delivery log (api.md §32.1, §32.3, §32.4) ---- */

export const DEFAULT_SMS_COUNTRY_PREFIXES: readonly string[] = [
  "+1",
  "+51",
  "+52",
  "+54",
  "+55",
  "+56",
  "+31",
  "+32",
  "+33",
  "+34",
  "+39",
  "+41",
  "+43",
  "+44",
  "+45",
  "+46",
  "+47",
  "+48",
  "+49",
  "+351",
  "+352",
  "+353",
  "+354",
  "+358",
  "+60",
  "+63",
  "+65",
  "+66",
  "+81",
  "+82",
  "+90",
  "+91",
  "+852",
  "+853",
  "+886",
  "+971",
  "+61",
  "+64",
];

export const DAILY_CAP_MAX = 2000;
export const COUNTRY_PREFIXES_MAX = 100;

const PREFIX_RE = /^\+[1-9]\d{0,3}$/;
const E164_NUMBER_RE = /^\+[1-9]\d{7,14}$/;
const GHANA_PREFIX = "+233";

export const countryPrefixesInput = z
  .array(
    z
      .string()
      .regex(PREFIX_RE, "must be a calling code such as +44")
      .refine(
        (value) => value !== GHANA_PREFIX,
        "cannot be +233, Ghana is always on the Ghana route",
      ),
  )
  .max(COUNTRY_PREFIXES_MAX, "must have at most 100 calling codes")
  .refine((values) => new Set(values).size === values.length, "must not repeat a calling code");

export const notificationSettingsInput = z
  .strictObject({
    emailProvider: z.enum(["plunk", "onesignal"]),
    ghanaSmsProvider: z.enum(["appstract_sms", "onesignal"]),
    fallbackEnabled: z.boolean(),
    internationalSms: z.strictObject({
      enabled: z.boolean(),
      dailyCap: z
        .number({ error: "must be a whole number from 0 to 2000" })
        .int("must be a whole number from 0 to 2000")
        .min(0, "must be a whole number from 0 to 2000")
        .max(DAILY_CAP_MAX, "must be a whole number from 0 to 2000"),
      countryPrefixes: countryPrefixesInput,
    }),
    otp: z.strictObject({
      viaOnesignal: z.boolean(),
      internationalEnabled: z.boolean(),
    }),
    pushEnabled: z.boolean(),
  })
  .refine((value) => !value.otp.internationalEnabled || value.internationalSms.enabled, {
    path: ["otp", "internationalEnabled"],
    message: "needs Text messages to other countries on first",
  })
  .refine((value) => !value.otp.internationalEnabled || value.otp.viaOnesignal, {
    path: ["otp", "internationalEnabled"],
    message: "needs Send sign-in codes through OneSignal on first",
  });

export type NotificationSettingsInput = z.infer<typeof notificationSettingsInput>;

export const routePreviewBlockedValues = [
  "international_off",
  "country_not_allowed",
  "daily_cap",
  "provider_off",
  "otp_international_off",
  "invalid_recipient",
] as const;
export type RoutePreviewBlocked = (typeof routePreviewBlockedValues)[number];

export const routePreviewInput = z.strictObject({
  to: z
    .string()
    .trim()
    .max(254)
    .refine(
      (value) => email.safeParse(value).success || E164_NUMBER_RE.test(value),
      "must be an email address or a phone number in international format",
    ),
  purpose: z.enum(["message", "otp"]),
});

export type RoutePreviewInput = z.infer<typeof routePreviewInput>;

export interface RoutePreviewAttempt {
  provider: "plunk" | "appstract_sms" | "onesignal";
  sender: string | null;
}

export interface RoutePreview {
  route: "email" | "ghana_sms" | "international_sms";
  attempts: RoutePreviewAttempt[];
  blocked: RoutePreviewBlocked | null;
  note: string | null;
}

export const notificationEventValues = [
  "booking.requested",
  "booking.confirmed",
  "booking.declined",
  "booking.cancelled",
  "booking.quote_ready",
  "payment.received",
  "review.requested",
  "chat.reply",
  "staff.booking_requested",
  "staff.booking_cancelled",
  "staff.payment_received",
  "staff.review_submitted",
  "staff.chat_waiting",
  "staff.sms_balance_low",
  "staff.sender_id_updated",
] as const;
export const notificationEvent = z.enum(notificationEventValues);
export type NotificationEvent = z.infer<typeof notificationEvent>;

export const notificationLogProviderValues = [
  "plunk",
  "appstract_sms",
  "onesignal",
  "log",
] as const;
export type NotificationLogProvider = (typeof notificationLogProviderValues)[number];
export const notificationLogRouteValues = [
  "email",
  "ghana_sms",
  "international_sms",
  "push",
] as const;

export const notificationLogQuery = pageQuery
  .extend({
    channel: notificationChannel.optional(),
    status: notificationStatus.optional(),
    template: z.string().min(1).max(100).optional(),
    reservationId: uuid.optional(),
    provider: z.enum(notificationLogProviderValues).optional(),
    event: notificationEvent.optional(),
    route: z.enum(notificationLogRouteValues).optional(),
    from: isoDate.optional(),
    to: isoDate.optional(),
  })
  .refine((value) => (value.from === undefined) === (value.to === undefined), {
    path: ["from"],
    message: "needs both from and to, or neither",
  });

export type NotificationLogQuery = z.infer<typeof notificationLogQuery>;

export type DeliveredVia = "email" | "sms" | "rcs" | "push";

export interface NotificationLogEntry {
  id: string;
  channel: NotificationChannel;
  provider: NotificationLogProvider;
  template: string;
  recipient: string;
  status: NotificationStatus;
  providerMessageId: string | null;
  error: string | null;
  test: boolean;
  reservationId: string | null;
  createdAt: string;
  event: string | null;
  route: NotificationLogRoute | null;
  deliveredVia: DeliveredVia | null;
  attemptCount: number;
  finalAt: string | null;
}

export type NotificationLogRoute = (typeof notificationLogRouteValues)[number];

export interface NotificationCost {
  currency: string;
  amountMinor: number;
}

export interface NotificationAttemptEvent {
  source: "send" | "webhook" | "reconcile";
  status: NotificationStatus;
  errorCode: string | null;
  occurredAt: string;
  applied: boolean;
}

export interface NotificationAttempt {
  seq: number;
  provider: NotificationLogProvider;
  status: NotificationStatus;
  providerMessageId: string | null;
  deliveredVia: DeliveredVia | null;
  errorCode: string | null;
  error: string | null;
  segments: number | null;
  encoding: string | null;
  cost: NotificationCost | null;
  refunded: boolean | null;
  test: boolean;
  createdAt: string;
  sentAt: string | null;
  deliveredAt: string | null;
  finalAt: string | null;
  events: NotificationAttemptEvent[];
}

export interface NotificationLogDetail extends NotificationLogEntry {
  attempts: NotificationAttempt[];
}

export const invitationEmailStatusValues = ["sent", "queued", "skipped", "failed"] as const;
export type InvitationEmailStatus = (typeof invitationEmailStatusValues)[number];

export type InviteOutcome =
  | Extract<InviteResult, { result: "member_added" }>
  | (Extract<InviteResult, { result: "invited" }> & {
      emailStatus?: InvitationEmailStatus;
      smsStatus?: InvitationEmailStatus;
    });

export interface InvitationResendResult {
  emailStatus?: InvitationEmailStatus;
  smsStatus?: InvitationEmailStatus;
}
