import assert from "node:assert/strict";
import { test } from "node:test";

import {
  appstractSettingInput,
  DEFAULT_SMS_COUNTRY_PREFIXES,
  integrationProvider,
  notificationLogQuery,
  notificationSettingsInput,
  oneSignalSettingInput,
  providerTestInput,
  routePreviewInput,
} from "./integrations.ts";

/*
 * api.md §32.2 request bodies for OneSignal and the AppStract webhook secret. The refusals come first: a bad app id,
 * sender, key or token, a missing app id on enable, unknown keys and a test body with the wrong channel fields are all
 * refused with the API's field names, and no refusal repeats the value it rejects (a key or token is a secret).
 */

const APP_ID = "5f0e2a4c-8b1d-4c3e-9a7f-2d6b1c0e9f81";
const MG_SENDER = `MG${"0123456789abcdef".repeat(2)}`;
const KEY = `os_v2_app_${"a".repeat(40)}`;
const TOKEN = "Abc_def-GHI_jkl-MNO_pqr-STU_vwx-12";
const SECRET_KEY = `os_v2_app_${"SECRETVALUE".repeat(3)}`;

function config(patch: Record<string, unknown> = {}) {
  return {
    appId: APP_ID,
    adminAppId: null,
    emailFromAddress: "bookings@ebaarhomes.com",
    emailFromName: "Ebaar Homes",
    emailReplyTo: null,
    smsFrom: "+233241234567",
    smsFromOtp: null,
    ...patch,
  };
}

test("an app id that is not a uuid is refused under config.appId", () => {
  const parsed = oneSignalSettingInput.safeParse({
    config: config({ appId: "not-a-uuid" }),
    enabled: false,
  });
  assert.equal(parsed.success, false);
  assert.deepEqual(parsed.error?.issues[0]?.path, ["config", "appId"]);
});

test("enabling without an app id is refused under config.appId", () => {
  const parsed = oneSignalSettingInput.safeParse({
    config: config({ appId: null }),
    enabled: true,
  });
  assert.equal(parsed.success, false);
  assert.deepEqual(parsed.error?.issues[0]?.path, ["config", "appId"]);
  assert.equal(parsed.error?.issues[0]?.message, "is required to enable this provider");
});

test("a sender is a messaging service id (MG and 32 lower-case hex) or an E.164 number only", () => {
  for (const smsFrom of [
    "MGXYZ",
    `MG${"0123456789ABCDEF".repeat(2)}`,
    "024123456",
    "+0233241234567",
    "EbaarHomes",
  ]) {
    const parsed = oneSignalSettingInput.safeParse({ config: config({ smsFrom }), enabled: false });
    assert.equal(parsed.success, false, smsFrom);
    assert.deepEqual(parsed.error?.issues[0]?.path, ["config", "smsFrom"]);
  }
  for (const smsFrom of [MG_SENDER, "+233241234567"]) {
    const parsed = oneSignalSettingInput.safeParse({ config: config({ smsFrom }), enabled: false });
    assert.equal(parsed.success, true, smsFrom);
  }
});

test("the OneSignal sender for codes follows the same rule under config.smsFromOtp", () => {
  const parsed = oneSignalSettingInput.safeParse({
    config: config({ smsFromOtp: "+123" }),
    enabled: false,
  });
  assert.equal(parsed.success, false);
  assert.deepEqual(parsed.error?.issues[0]?.path, ["config", "smsFromOtp"]);
});

test("an API key must start with os_v2_app_ and is refused without echoing it", () => {
  const bad = `wrong_${"SECRETVALUE".repeat(3)}`;
  const parsed = oneSignalSettingInput.safeParse({
    config: config(),
    secrets: { apiKey: bad },
    enabled: true,
  });
  assert.equal(parsed.success, false);
  assert.deepEqual(parsed.error?.issues[0]?.path, ["secrets", "apiKey"]);
  assert.equal(JSON.stringify(parsed.error?.issues).includes(bad), false);
  const admin = oneSignalSettingInput.safeParse({
    config: config(),
    secrets: { adminApiKey: `os_v2_app_${"x".repeat(5)}` },
    enabled: false,
  });
  assert.equal(admin.success, false);
  assert.deepEqual(admin.error?.issues[0]?.path, ["secrets", "adminApiKey"]);
});

test("an event stream token must be 32 to 200 letters, digits, _ or -", () => {
  const short = oneSignalSettingInput.safeParse({
    config: config(),
    secrets: { eventStreamToken: TOKEN.slice(0, 31) },
    enabled: false,
  });
  assert.equal(short.success, false);
  assert.deepEqual(short.error?.issues[0]?.path, ["secrets", "eventStreamToken"]);
  assert.equal(JSON.stringify(short.error?.issues).includes(TOKEN.slice(0, 31)), false);
  const plus = oneSignalSettingInput.safeParse({
    config: config(),
    secrets: { eventStreamToken: `${TOKEN}+` },
    enabled: false,
  });
  assert.equal(plus.success, false);
  const ok = oneSignalSettingInput.safeParse({
    config: config(),
    secrets: { eventStreamToken: TOKEN },
    enabled: false,
  });
  assert.equal(ok.success, true);
});

test("unknown keys are refused in OneSignal config and secrets", () => {
  assert.equal(
    oneSignalSettingInput.safeParse({ config: config({ token: "x" }), enabled: false }).success,
    false,
  );
  assert.equal(
    oneSignalSettingInput.safeParse({
      config: config(),
      secrets: { webhookSecret: "whsec_0123456789abcdef" },
      enabled: false,
    }).success,
    false,
  );
});

test("a complete OneSignal setting passes, and a secret is never echoed on refusal", () => {
  const ok = oneSignalSettingInput.safeParse({
    config: config({
      adminAppId: APP_ID,
      emailReplyTo: "help@ebaarhomes.com",
      smsFromOtp: MG_SENDER,
    }),
    secrets: { apiKey: KEY, adminApiKey: KEY, eventStreamToken: TOKEN },
    enabled: true,
  });
  assert.equal(ok.success, true);
  const refused = oneSignalSettingInput.safeParse({
    config: config({ appId: "nope" }),
    secrets: { apiKey: SECRET_KEY },
    enabled: true,
  });
  assert.equal(refused.success, false);
  assert.equal(JSON.stringify(refused.error?.issues).includes(SECRET_KEY), false);
});

test("the AppStract webhook secret is whsec_ and 16 to 200 characters, and can be saved alone", () => {
  const alone = appstractSettingInput.safeParse({
    config: { senderId: "EbaarHomes" },
    secrets: { webhookSecret: "whsec_testsecret0000000000" },
    enabled: true,
  });
  assert.equal(alone.success, true);
  const bad = appstractSettingInput.safeParse({
    config: { senderId: "EbaarHomes" },
    secrets: { webhookSecret: "secret_testsecret0000000000" },
    enabled: true,
  });
  assert.equal(bad.success, false);
  assert.deepEqual(bad.error?.issues[0]?.path, ["secrets", "webhookSecret"]);
});

test("the provider list includes OneSignal and the test route takes one channel per body", () => {
  assert.equal(integrationProvider.safeParse("onesignal").success, true);
  const email = providerTestInput.onesignal.safeParse({ channel: "email", to: "name@example.com" });
  assert.equal(email.success, true);
  const sms = providerTestInput.onesignal.safeParse({ channel: "sms", to: "+233241234567" });
  assert.equal(sms.success, true);
  const push = providerTestInput.onesignal.safeParse({ channel: "push" });
  assert.equal(push.success, true);

  // Wrong channel fields: an SMS to a national number, a push with a recipient, an unknown channel.
  assert.equal(
    providerTestInput.onesignal.safeParse({ channel: "sms", to: "024 123 4567" }).success,
    false,
  );
  assert.equal(
    providerTestInput.onesignal.safeParse({ channel: "push", to: "+233241234567" }).success,
    false,
  );
  assert.equal(
    providerTestInput.onesignal.safeParse({ channel: "rcs", to: "+233241234567" }).success,
    false,
  );
  assert.equal(providerTestInput.onesignal.safeParse({ channel: "email" }).success, false);
});

/* ---- routing settings, route check and delivery log (NT-14, api.md §32.1, §32.3, §32.4) ---- */

function routing(
  patch: Record<string, unknown> = {},
  nested: { internationalSms?: object; otp?: object } = {},
) {
  const base = {
    emailProvider: "plunk",
    ghanaSmsProvider: "appstract_sms",
    fallbackEnabled: true,
    internationalSms: {
      enabled: false,
      dailyCap: 100,
      countryPrefixes: ["+44", "+1"],
    },
    otp: { viaOnesignal: false, internationalEnabled: false },
    pushEnabled: false,
  };
  const internationalSms = { ...base.internationalSms, ...nested.internationalSms };
  const otp = { ...base.otp, ...nested.otp };
  return { ...base, ...patch, internationalSms, otp };
}

test("a daily cap outside 0 to 2000 is refused, and the edges are accepted", () => {
  // Negative first: the cap is refused on the client and the server alike.
  for (const dailyCap of [-1, 2001, 1.5, Number.NaN]) {
    const result = notificationSettingsInput.safeParse(
      routing({}, { internationalSms: { dailyCap } }),
    );
    assert.equal(result.success, false, `dailyCap ${dailyCap} must be refused`);
    assert.ok(
      result.error?.issues.some((issue) => issue.path.join(".") === "internationalSms.dailyCap"),
      "the refusal names the field",
    );
  }
  assert.equal(
    notificationSettingsInput.safeParse(routing({}, { internationalSms: { dailyCap: 0 } })).success,
    true,
  );
  assert.equal(
    notificationSettingsInput.safeParse(routing({}, { internationalSms: { dailyCap: 2000 } }))
      .success,
    true,
  );
});

test("Ghana's +233 cannot be added as a country, and a repeated or malformed code is refused", () => {
  const ghana = notificationSettingsInput.safeParse(
    routing({}, { internationalSms: { countryPrefixes: ["+233"] } }),
  );
  assert.equal(ghana.success, false);
  const repeated = notificationSettingsInput.safeParse(
    routing({}, { internationalSms: { countryPrefixes: ["+44", "+44"] } }),
  );
  assert.equal(repeated.success, false);
  for (const bad of ["44", "+0", "+44 ", "+12345", "+4a"]) {
    const result = notificationSettingsInput.safeParse(
      routing({}, { internationalSms: { countryPrefixes: [bad] } }),
    );
    assert.equal(result.success, false, `${bad} must be refused`);
  }
  const hundredOne = Array.from({ length: 101 }, (_, index) => `+${index + 2}`);
  assert.equal(
    notificationSettingsInput.safeParse(
      routing({}, { internationalSms: { countryPrefixes: hundredOne } }),
    ).success,
    false,
  );
});

test("sign-in codes to other countries need both switches on first", () => {
  // Negative first: each prerequisite alone is refused.
  const onlyCodes = notificationSettingsInput.safeParse(
    routing({}, { otp: { viaOnesignal: true, internationalEnabled: true } }),
  );
  assert.equal(onlyCodes.success, false);
  assert.ok(
    onlyCodes.error?.issues.some((issue) => issue.path.join(".") === "otp.internationalEnabled"),
  );
  const onlyInternational = notificationSettingsInput.safeParse(
    routing(
      {},
      {
        internationalSms: { enabled: true },
        otp: { viaOnesignal: false, internationalEnabled: true },
      },
    ),
  );
  assert.equal(onlyInternational.success, false);
  const both = notificationSettingsInput.safeParse(
    routing(
      {},
      {
        internationalSms: { enabled: true },
        otp: { viaOnesignal: true, internationalEnabled: true },
      },
    ),
  );
  assert.equal(both.success, true);
});

test("the routing settings take only the API's keys and provider names", () => {
  assert.equal(
    notificationSettingsInput.safeParse(routing({ emailProvider: "twilio" })).success,
    false,
  );
  assert.equal(
    notificationSettingsInput.safeParse(routing({ ghanaSmsProvider: "plunk" })).success,
    false,
  );
  assert.equal(notificationSettingsInput.safeParse(routing({ extra: true })).success, false);
  const { pushEnabled: _omitted, ...missingPush } = routing();
  assert.equal(notificationSettingsInput.safeParse(missingPush).success, false);
  assert.equal(notificationSettingsInput.safeParse(routing({ pushEnabled: true })).success, true);
});

test("the default country list is the 38 prefixes of data-model.md §12.2 and never Ghana", () => {
  assert.equal(DEFAULT_SMS_COUNTRY_PREFIXES.length, 38);
  assert.equal(new Set(DEFAULT_SMS_COUNTRY_PREFIXES).size, 38);
  assert.equal(DEFAULT_SMS_COUNTRY_PREFIXES.includes("+233"), false);
  assert.equal(
    notificationSettingsInput.safeParse(
      routing({}, { internationalSms: { countryPrefixes: [...DEFAULT_SMS_COUNTRY_PREFIXES] } }),
    ).success,
    true,
  );
});

test("a route check takes an email or an E.164 number and a purpose, and nothing else", () => {
  // Negative first: a national number, free text and an unknown purpose are refused.
  assert.equal(
    routePreviewInput.safeParse({ to: "024 123 4567", purpose: "message" }).success,
    false,
  );
  assert.equal(
    routePreviewInput.safeParse({ to: "not a contact", purpose: "message" }).success,
    false,
  );
  assert.equal(
    routePreviewInput.safeParse({ to: "name@example.com", purpose: "push" }).success,
    false,
  );
  assert.equal(
    routePreviewInput.safeParse({ to: "name@example.com", purpose: "message", sendNow: true })
      .success,
    false,
  );
  assert.equal(routePreviewInput.safeParse({ to: "+233241234567", purpose: "otp" }).success, true);
  assert.equal(
    routePreviewInput.safeParse({ to: "name@example.com", purpose: "message" }).success,
    true,
  );
});

test("the log query takes known filters, and from and to only as a pair of real days", () => {
  // Negative first: unknown providers, events and routes, a half range and an impossible day.
  assert.equal(notificationLogQuery.safeParse({ provider: "twilio" }).success, false);
  assert.equal(notificationLogQuery.safeParse({ event: "booking.gone" }).success, false);
  assert.equal(notificationLogQuery.safeParse({ route: "push_all" }).success, false);
  assert.equal(notificationLogQuery.safeParse({ from: "2026-12-01" }).success, false);
  assert.equal(
    notificationLogQuery.safeParse({ from: "2026-02-30", to: "2026-03-01" }).success,
    false,
  );
  assert.equal(notificationLogQuery.safeParse({ limit: 101 }).success, false);
  const ok = notificationLogQuery.safeParse({
    provider: "appstract_sms",
    event: "booking.confirmed",
    route: "ghana_sms",
    channel: "push",
    status: "delivered",
    from: "2026-11-27",
    to: "2026-12-04",
    limit: 25,
  });
  assert.equal(ok.success, true);
});
