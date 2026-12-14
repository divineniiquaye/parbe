import assert from "node:assert/strict";
import { test } from "node:test";

import { providerSettingInput, providerTestInput } from "@superhost/validation";
import type { ProviderSetting } from "@superhost/validation";
import type { NotificationSettings } from "@superhost/validation";

import {
  EVENT_LABEL,
  LOG_SECTION_ID,
  logDetailHref,
  logHref,
  logPresetRange,
  parseLogFilters,
  parseLogParam,
  recipientText,
  SOURCE_LABEL,
  STATUS_PILL,
  templateLabel,
  VIA_LABEL,
} from "./delivery-log.ts";
import { describeProviderError, describeRoutingError } from "./errors.ts";
import {
  costLines,
  deliveryTiles,
  effectiveTone,
  lastEventText,
  PROBLEM_SENTENCE,
  problemSentences,
  statsRange,
} from "./overview.ts";
import {
  createStreamToken,
  integrationAccess,
  modeNote,
  oneSignalBody,
  paystackKeyLast4,
  paystackModeNote,
  paystackModeOf,
  pillStatus,
  settingBody,
  storedKeyLabel,
  testBlocker,
  testBody,
  testTargets,
} from "./providers.ts";
import {
  attemptLine,
  BLOCKED_SENTENCE,
  canChangeRouting,
  countryLabel,
  countryOptions,
  fallbackText,
  forcedOff,
  internationalCodeHelp,
  internationalCodesAllowed,
  oneSignalCountryList,
  providerText,
  settingsToValues,
} from "./routing.ts";
import { DEFAULT_TAB, parseIntegrationTab, tabHref } from "./tabs.ts";

const SECRET = "fake-key-9f2c-do-not-echo";

function setting(patch: Partial<ProviderSetting> = {}): ProviderSetting {
  return {
    provider: "plunk",
    status: "active",
    mode: "live",
    config: { fromEmail: "bookings@ebaarhomes.com", fromName: "Ebaar Homes", replyTo: null },
    secretLast4: { apiKey: "9f2c" },
    lastTestedAt: null,
    lastTestError: null,
    updatedAt: null,
    updatedBy: null,
    ...patch,
  };
}

/* ---- refusals first ---- */

test("a refused save never repeats the API key it was given", () => {
  const short = "abc-123";
  const refused = providerSettingInput.plunk.safeParse({
    config: { fromEmail: "not-an-address", extra: SECRET },
    secrets: { apiKey: short, token: SECRET },
    enabled: "yes",
  });
  assert.equal(refused.success, false);
  const text = JSON.stringify(refused.error?.issues);
  assert.equal(text.includes(short), false);
  assert.equal(text.includes(SECRET), false);
});

test("an API key outside 8 to 512 characters is refused", () => {
  for (const apiKey of ["", "1234567", "   1234567   ", "k".repeat(513)]) {
    const parsed = providerSettingInput.plunk.safeParse({
      config: {},
      secrets: { apiKey },
      enabled: false,
    });
    assert.equal(parsed.success, false, `length ${apiKey.length}`);
    assert.deepEqual(parsed.error?.issues[0]?.path, ["secrets", "apiKey"]);
  }
});

test("unknown keys are refused, and one provider's field is unknown to the other", () => {
  const cases = [
    providerSettingInput.plunk.safeParse({ config: { senderId: "EbaarHomes" }, enabled: false }),
    providerSettingInput.appstract_sms.safeParse({ config: { fromEmail: null }, enabled: false }),
    providerSettingInput.plunk.safeParse({ config: {}, enabled: false, apiKey: SECRET }),
    providerTestInput.plunk.safeParse({ to: "a@example.com", secrets: { apiKey: SECRET } }),
  ];
  for (const parsed of cases) assert.equal(parsed.success, false);
});

test("a provider cannot be enabled without its required sender field", () => {
  const email = providerSettingInput.plunk.safeParse({
    config: { fromEmail: null },
    enabled: true,
  });
  const sms = providerSettingInput.appstract_sms.safeParse({ config: {}, enabled: true });
  assert.deepEqual(email.error?.issues[0]?.path, ["config", "fromEmail"]);
  assert.deepEqual(sms.error?.issues[0]?.path, ["config", "senderId"]);
  assert.equal(
    providerSettingInput.plunk.safeParse({ config: {}, enabled: false }).success,
    true,
    "a disabled provider may be saved half filled",
  );
});

test("a sender ID is 1 to 11 letters or digits and keeps its case", () => {
  for (const senderId of ["Ebaar Homes", "EbaarHomes12", "Ebaar-Homes", "Ébaar"]) {
    const parsed = providerSettingInput.appstract_sms.safeParse({
      config: { senderId },
      enabled: false,
    });
    assert.equal(parsed.success, false, senderId);
  }
  const kept = providerSettingInput.appstract_sms.parse({
    config: { senderId: " EbaarHomes " },
    enabled: true,
  });
  assert.equal(kept.config.senderId, "EbaarHomes");
});

test("a test SMS goes only to a Ghana mobile number, sent as +233", () => {
  for (const to of ["+14155550123", "0301234567", "02412345", "+2332412345678", "owner@a.com"]) {
    assert.equal(providerTestInput.appstract_sms.safeParse({ to }).success, false, to);
  }
  for (const to of ["024 123 4567", "233241234567", "+233-24-123-4567"]) {
    assert.deepEqual(providerTestInput.appstract_sms.parse({ to }), { to: "+233241234567" }, to);
  }
  assert.equal(providerTestInput.plunk.safeParse({ to: "+233241234567" }).success, false);
});

/* ---- the PUT body ---- */

test("a blank key field keeps the stored secret: no `secrets` is sent", () => {
  const body = settingBody("plunk", {
    config: { fromEmail: " a@example.com ", fromName: "", replyTo: "   ", senderId: "ignored" },
    apiKey: "   ",
    enabled: true,
  });
  assert.deepEqual(body, {
    config: { fromEmail: "a@example.com", fromName: null, replyTo: null },
    enabled: true,
  });
  assert.equal(providerSettingInput.plunk.safeParse(body).success, true);
});

test("a typed key is sent once, under secrets, with only that provider's config", () => {
  const body = settingBody("appstract_sms", {
    config: { senderId: "EbaarHomes", fromEmail: "ignored@example.com" },
    apiKey: SECRET,
    enabled: false,
  });
  assert.deepEqual(body, {
    config: { senderId: "EbaarHomes" },
    secrets: { apiKey: SECRET },
    enabled: false,
  });
});

/* ---- what the card shows ---- */

test("the pill says live only when the API would really send", () => {
  assert.equal(pillStatus(setting()), "active");
  assert.equal(pillStatus(setting({ mode: "log" })), "disabled");
  assert.equal(pillStatus(setting({ status: "error", mode: "log" })), "error");
});

test("a provider with no key is not configured, and no secret is shown for it", () => {
  const none = setting({ status: "not_configured", mode: "log", secretLast4: {}, config: {} });
  assert.equal(pillStatus(none), "not_configured");
  assert.match(modeNote(none) ?? "", /^Not configured\./);
  // A row that is switched on but holds no key is still not configured.
  assert.equal(pillStatus(setting({ secretLast4: {} })), "not_configured");
  assert.equal(storedKeyLabel(undefined), null);
  assert.equal(storedKeyLabel("9f2c"), "•••• 9f2c");
  assert.equal(JSON.stringify(none).includes(SECRET), false);
});

test("log mode is explained, and an enabled provider stuck in it says why to look", () => {
  assert.equal(modeNote(setting()), null);
  const off = modeNote(setting({ status: "disabled", mode: "log" }));
  assert.match(off ?? "", /^Log mode — messages are recorded, not sent\.$/);
  assert.match(modeNote(setting({ mode: "log" })) ?? "", /switched on, but/);
});

test("a test needs a stored key and the sender field", () => {
  assert.equal(testBlocker(setting()), null);
  assert.equal(testBlocker(setting({ status: "disabled", mode: "log" })), null);
  assert.match(testBlocker(setting({ secretLast4: {} })) ?? "", /API key/);
  assert.match(testBlocker(setting({ config: { fromEmail: null } })) ?? "", /From email/);
  assert.match(
    testBlocker(setting({ provider: "appstract_sms", config: { senderId: null } })) ?? "",
    /Sender ID/,
  );
});

/* ---- API refusals ---- */

function rule(name: string): string {
  return describeProviderError({ status: 422, details: { rule: name } }) ?? "";
}

test("API rules and rate limits become plain sentences", () => {
  assert.match(rule("secret_required"), /API key/);
  assert.match(rule("config_required"), /sender details/);
  assert.match(rule("secret_unreadable"), /Replace/);
  assert.match(rule("no_push_subscription"), /Turn on push in the admin app/);
  assert.match(
    describeProviderError({ status: 429, details: { retryAfterSeconds: 61 } }) ?? "",
    /in 2 minutes/,
  );
  assert.match(
    describeProviderError({ status: 429, details: { retryAfterSeconds: 20 } }) ?? "",
    /in 1 minute\./,
  );
  assert.match(describeProviderError({ status: 429 }) ?? "", /later/);
  assert.match(describeProviderError({ status: 500 }) ?? "", /encryption key/);
  assert.equal(describeProviderError({ status: 403 }), null);
  assert.equal(rule("something_else"), "");
});

/* ---- delivery log: filters, links and masked recipients (api.md §32.4) ---- */

test("only known log filters reach the API, and a half range or a backwards one is dropped", () => {
  // Negative first: unknown values, a list where one value goes, an impossible day, a half range.
  assert.deepEqual(
    parseLogFilters({ channel: "pigeon", status: "ok", provider: "twilio", event: "booking.gone" }),
    {},
  );
  assert.deepEqual(parseLogFilters({ channel: ["sms", "email"], status: undefined }), {});
  assert.deepEqual(parseLogFilters({ from: "2026-02-30", to: "2026-03-01" }), {});
  assert.deepEqual(parseLogFilters({ from: "2026-12-01" }), {});
  assert.deepEqual(parseLogFilters({ from: "2026-12-05", to: "2026-12-01" }), {});
  assert.deepEqual(
    parseLogFilters({
      channel: "sms",
      status: "delivered",
      provider: "onesignal",
      event: "booking.confirmed",
      from: "2026-11-27",
      to: "2026-12-04",
    }),
    {
      channel: "sms",
      status: "delivered",
      provider: "onesignal",
      event: "booking.confirmed",
      from: "2026-11-27",
      to: "2026-12-04",
    },
  );
});

test("a log link keeps the filters, opens one message by id, and never carries a cursor", () => {
  const filters = {
    channel: "sms",
    status: "failed",
    from: "2026-11-27",
    to: "2026-12-04",
  } as const;
  const id = "5f0e2a4c-8b1d-4c3e-9a7f-2d6b1c0e9f81";
  assert.equal(
    logHref(filters),
    "/settings/integrations?tab=delivery-log&channel=sms&status=failed&from=2026-11-27&to=2026-12-04#delivery-log",
  );
  assert.equal(
    logDetailHref(filters, id),
    `/settings/integrations?tab=delivery-log&channel=sms&status=failed&from=2026-11-27&to=2026-12-04&log=${id}#delivery-log`,
  );
  assert.equal(logHref({}), "/settings/integrations?tab=delivery-log#delivery-log");
  assert.equal(LOG_SECTION_ID, "delivery-log");
});

test("only a message id in the link opens the details; anything else opens none", () => {
  // Negative first: a path, a script, a short id, and a repeated parameter.
  assert.equal(parseLogParam("../../etc/passwd"), null);
  assert.equal(parseLogParam("<script>"), null);
  assert.equal(parseLogParam("5f0e2a4c-8b1d"), null);
  assert.equal(parseLogParam(["5f0e2a4c-8b1d-4c3e-9a7f-2d6b1c0e9f81", "x"]), null);
  assert.equal(
    parseLogParam("5f0e2a4c-8b1d-4c3e-9a7f-2d6b1c0e9f81"),
    "5f0e2a4c-8b1d-4c3e-9a7f-2d6b1c0e9f81",
  );
});

test("a recipient is shown only masked: a raw address or number is replaced by Hidden", () => {
  // Negative first: the raw forms that must never reach a row.
  assert.equal(recipientText("bookings@ebaarhomes.com"), "Hidden");
  assert.equal(recipientText("+233241234567"), "Hidden");
  assert.equal(recipientText("024 123 4567"), "Hidden");
  assert.equal(recipientText("+1 (415) 555-0199"), "Hidden");
  // The API's masked forms and a plain label pass unchanged.
  assert.equal(recipientText("b***@ebaarhomes.com"), "b***@ebaarhomes.com");
  assert.equal(recipientText("+23324***67"), "+23324***67");
  assert.equal(recipientText("admin push subscription"), "admin push subscription");
});

test("every notification status has its §9.1 words and tone, and none is coloured alone", () => {
  assert.equal(Object.keys(STATUS_PILL).length, 10);
  assert.deepEqual(STATUS_PILL.queued, { label: "QUEUED", tone: "outline" });
  assert.deepEqual(STATUS_PILL.sent, { label: "SENT", tone: "sandy" });
  assert.deepEqual(STATUS_PILL.delivered, { label: "DELIVERED", tone: "ink" });
  assert.deepEqual(STATUS_PILL.undelivered, { label: "UNDELIVERED", tone: "clay" });
  assert.deepEqual(STATUS_PILL.failed, { label: "FAILED", tone: "danger" });
  assert.deepEqual(STATUS_PILL.expired, { label: "NO REPORT", tone: "muted" });
  assert.deepEqual(STATUS_PILL.bounced, { label: "BOUNCED", tone: "danger" });
  assert.deepEqual(STATUS_PILL.suppressed, { label: "OPTED OUT", tone: "muted" });
  assert.deepEqual(STATUS_PILL.logged, { label: "LOGGED", tone: "muted" });
  assert.deepEqual(STATUS_PILL.skipped, { label: "SKIPPED", tone: "muted" });
  for (const pill of Object.values(STATUS_PILL)) assert.notEqual(pill.label, "");
  assert.equal(VIA_LABEL.rcs, "RCS");
  assert.equal(SOURCE_LABEL.webhook, "WEBHOOK");
  assert.equal(EVENT_LABEL["booking.confirmed"], "Booking confirmed");
});

test("the day presets are half-open org-local days that end tomorrow", () => {
  assert.deepEqual(logPresetRange(1, "2026-12-03"), { from: "2026-12-03", to: "2026-12-04" });
  assert.deepEqual(logPresetRange(7, "2026-12-03"), { from: "2026-11-27", to: "2026-12-04" });
  assert.deepEqual(logPresetRange(30, "2026-12-03"), { from: "2026-11-04", to: "2026-12-04" });
});

test("template names read as words, and an unknown one is still readable", () => {
  assert.equal(templateLabel("otp_sms"), "One-time code");
  assert.equal(templateLabel("integration_test"), "Connection test");
  assert.equal(templateLabel("something_new"), "Something new");
});

/* ---- routing: the matrix, the switches and the country list (api.md §32.1, §32.3) ---- */

const ROUTING_VALUES = {
  emailProvider: "plunk" as const,
  ghanaSmsProvider: "appstract_sms" as const,
  fallbackEnabled: true,
  internationalSms: { enabled: false, dailyCap: 100, countryPrefixes: ["+44"] },
  otp: { viaOnesignal: false, internationalEnabled: false },
  pushEnabled: false,
};

test("the Provider column follows the form for the fixed rows (providers.md §13.2)", () => {
  assert.equal(providerText("email", ROUTING_VALUES), "Plunk");
  assert.equal(providerText("ghana_sms", ROUTING_VALUES), "AppStract");
  // A code uses Plunk and AppStract unless it goes through OneSignal.
  assert.equal(providerText("otp_email", ROUTING_VALUES), "Plunk");
  assert.equal(providerText("otp_ghana_sms", ROUTING_VALUES), "AppStract");
  const viaOneSignal = {
    ...ROUTING_VALUES,
    otp: { viaOnesignal: true, internationalEnabled: false },
  };
  assert.equal(providerText("otp_email", viaOneSignal), "Same as email");
  assert.equal(providerText("otp_ghana_sms", viaOneSignal), "Same as SMS in Ghana");
  for (const route of ["international_sms", "otp_international_sms", "push"] as const) {
    assert.equal(providerText(route, ROUTING_VALUES), "OneSignal", route);
  }
  assert.equal(fallbackText(null), "Nothing else");
  assert.equal(fallbackText("onesignal"), "OneSignal");
});

test("the Switches depend on each other: sign-in codes to other countries need both prerequisites", () => {
  // Negative first: each prerequisite alone, and neither, are refused.
  const both = {
    ...ROUTING_VALUES,
    internationalSms: { ...ROUTING_VALUES.internationalSms, enabled: true },
    otp: { viaOnesignal: true, internationalEnabled: false },
  };
  assert.equal(internationalCodesAllowed(ROUTING_VALUES), false);
  assert.equal(
    internationalCodesAllowed({
      ...both,
      internationalSms: { ...both.internationalSms, enabled: false },
    }),
    false,
  );
  assert.equal(
    internationalCodesAllowed({
      ...both,
      otp: { viaOnesignal: false, internationalEnabled: false },
    }),
    false,
  );
  assert.equal(internationalCodesAllowed(both), true);
  assert.equal(
    internationalCodeHelp(ROUTING_VALUES),
    "Turn on Text messages to other countries and Send sign-in codes through OneSignal first.",
  );
  assert.equal(internationalCodeHelp(both), null);
  // Turning a prerequisite off forces the code switch off; turning other switches off does not.
  assert.equal(forcedOff("internationalSms.enabled", false), "otp.internationalEnabled");
  assert.equal(forcedOff("otp.viaOnesignal", false), "otp.internationalEnabled");
  assert.equal(forcedOff("internationalSms.enabled", true), null);
  assert.equal(forcedOff("fallbackEnabled", false), null);
  assert.equal(forcedOff("pushEnabled", false), null);
});

test("the country list names each calling code, lists shared codes together, and never offers Ghana", () => {
  const options = countryOptions();
  assert.equal(
    options.some((option) => option.code === "+233"),
    false,
  );
  const uk = options.find((option) => option.code === "+44");
  assert.ok(uk?.label.startsWith("+44 "), "the label starts with the code");
  assert.ok(uk?.label.includes("United Kingdom"));
  const north = options.find((option) => option.code === "+1");
  assert.ok(north?.label.includes("United States") && north.label.includes("Canada"));
  assert.equal(options[0]?.code, "+1", "codes are listed in numeric order");
  assert.equal(countryLabel("+999"), "+999", "a code the list does not know is shown as it is");
  assert.equal(countryLabel("+44"), uk?.label);
  assert.deepEqual(oneSignalCountryList(), [...oneSignalCountryList()]);
  assert.equal(oneSignalCountryList().length, 38);
  assert.equal(oneSignalCountryList().includes("+233"), false);
});

test("the form baseline is the stored settings, with every key the save sends", () => {
  const stored: NotificationSettings = {
    emailProvider: "onesignal",
    ghanaSmsProvider: "onesignal",
    fallbackEnabled: false,
    internationalSms: { enabled: true, dailyCap: 250, sentToday: 4, countryPrefixes: ["+44"] },
    otp: { viaOnesignal: true, internationalEnabled: false },
    pushEnabled: true,
    routes: [],
    updatedAt: null,
    updatedBy: null,
  };
  assert.deepEqual(settingsToValues(stored), {
    emailProvider: "onesignal",
    ghanaSmsProvider: "onesignal",
    fallbackEnabled: false,
    internationalSms: { enabled: true, dailyCap: 250, countryPrefixes: ["+44"] },
    otp: { viaOnesignal: true, internationalEnabled: false },
    pushEnabled: true,
  });
});

test("a route check sentence is the fixed copy, one per refusal, and the attempts read as lines", () => {
  assert.equal(Object.keys(BLOCKED_SENTENCE).length, 6);
  assert.equal(BLOCKED_SENTENCE.international_off, "Text messages to other countries are off.");
  assert.equal(BLOCKED_SENTENCE.country_not_allowed, "This country is not in your list.");
  assert.equal(BLOCKED_SENTENCE.daily_cap, "Today's limit for other countries is reached.");
  assert.equal(BLOCKED_SENTENCE.provider_off, "No provider for this route is live.");
  assert.equal(BLOCKED_SENTENCE.otp_international_off, "Sign-in codes to other countries are off.");
  assert.equal(BLOCKED_SENTENCE.invalid_recipient, "This is not a valid email or phone number.");
  assert.equal(
    attemptLine({ provider: "onesignal", sender: "MG0123" }, 0),
    "1. OneSignal (sender MG0123)",
  );
  assert.equal(attemptLine({ provider: "plunk", sender: null }, 1), "2. Plunk");
});

test("only the owner changes routing or runs a check; the API's rule wording is one sentence", () => {
  // Negative first: every other role is refused in the action and disabled on screen.
  for (const role of ["admin", "manager", "support", "cleaner", "maintenance"] as const) {
    assert.equal(canChangeRouting(role), false, role);
  }
  assert.equal(canChangeRouting("owner"), true);
  assert.equal(
    describeRoutingError({ status: 422, details: { rule: "international_otp_requires_switches" } }),
    "Turn on Text messages to other countries and Send sign-in codes through OneSignal first.",
  );
  assert.equal(describeRoutingError({ status: 422, details: { rule: "unknown_rule" } }), null);
  assert.equal(describeRoutingError({ status: 403 }), null);
});

/* ---- Paystack test and live modes ---- */

test("Paystack keeps a test key and a live key with the right prefixes", () => {
  const parsed = providerSettingInput.paystack.parse({
    config: { mode: "test" },
    secrets: {
      testApiKey: "sk_test_1234567890",
      liveApiKey: "sk_live_abcdefghij",
    },
    enabled: true,
  });
  assert.equal(parsed.config.mode, "test");
  assert.equal(parsed.secrets?.testApiKey, "sk_test_1234567890");
  assert.equal(parsed.secrets?.liveApiKey, "sk_live_abcdefghij");

  const wrongLive = providerSettingInput.paystack.safeParse({
    config: { mode: "live" },
    secrets: { liveApiKey: "sk_test_1234567890" },
    enabled: true,
  });
  assert.equal(wrongLive.success, false);
  assert.deepEqual(wrongLive.error?.issues[0]?.path, ["secrets", "liveApiKey"]);
});

test("a Paystack card defaults missing modes to test and blocks a mode without its key", () => {
  const testSetting = setting({
    provider: "paystack",
    config: { mode: "test" },
    secretLast4: { testApiKey: "1234" },
  });
  const live = setting({
    provider: "paystack",
    config: { mode: "live" },
    secretLast4: { testApiKey: "1234" },
  });
  assert.equal(paystackModeOf(setting({ provider: "paystack", config: {} })), "test");
  assert.equal(paystackKeyLast4(testSetting, "test"), "1234");
  assert.match(paystackModeNote(testSetting), /Test mode.*No real money/);
  assert.match(paystackModeNote(live), /Live mode.*real charges/);
  assert.equal(testBlocker(testSetting), null);
  assert.match(testBlocker(live) ?? "", /live key/);
});

/* ---- OneSignal, the signing secret and the stream token ---- */

const plain = (lines: string[]) => lines.map((line) => line.replace(/\u00a0/g, " "));

const ONESIGNAL_KEY = "os_v2_app_abcdefghijklmnopqrstuvwxyz";
const APP_ID = "5f0e2a4c-8b1d-4c3e-9a7f-2d6b1c0e9f81";

function oneSignal(patch: Partial<ProviderSetting> = {}): ProviderSetting {
  return setting({
    provider: "onesignal",
    config: {
      appId: APP_ID,
      adminAppId: null,
      emailFromAddress: "bookings@ebaarhomes.com",
      emailFromName: null,
      emailReplyTo: null,
      smsFrom: null,
      smsFromOtp: null,
    },
    secretLast4: { apiKey: "wxyz" },
    ...patch,
  });
}

test("a push test is blocked until the admin app id and key are saved", () => {
  assert.match(testBlocker(oneSignal(), "push") ?? "", /Admin App ID and key/);
  assert.equal(
    testBlocker(
      oneSignal({
        config: { ...oneSignal().config, adminAppId: APP_ID },
        secretLast4: { apiKey: "wxyz", adminApiKey: "qrst" },
      }),
      "push",
    ),
    null,
  );
  assert.match(testBlocker(oneSignal(), "sms") ?? "", /SMS sender/);
  assert.equal(testBlocker(oneSignal(), "email"), null);
  assert.match(testBlocker(oneSignal({ secretLast4: {} }), "email") ?? "", /API key/);
});

test("the test body carries the route's fields only, never a key or secrets", () => {
  assert.deepEqual(testBody("onesignal", "push", " ignored@example.com "), { channel: "push" });
  assert.deepEqual(testBody("onesignal", "sms", " +233241234567 "), {
    channel: "sms",
    to: "+233241234567",
  });
  assert.deepEqual(testBody("plunk", "email", " a@example.com "), { to: "a@example.com" });
  for (const body of [
    testBody("onesignal", "email", "a@example.com"),
    testBody("appstract_sms", "sms", "+233241234567"),
  ]) {
    assert.equal(
      Object.keys(body).some((key) => /secret|key/i.test(key)),
      false,
    );
  }
});

test("testTargets offers only providers with a key saved, and never Paystack", () => {
  const settings = [
    setting({ provider: "plunk", secretLast4: {} }),
    setting({ provider: "appstract_sms", secretLast4: { apiKey: "1234" } }),
    oneSignal(),
    setting({ provider: "paystack", secretLast4: { testApiKey: "1234" } }),
  ];
  assert.deepEqual(
    testTargets(settings).map((entry) => entry.provider),
    ["appstract_sms", "onesignal"],
  );
});

test("the OneSignal save body sends each config key and only the secrets typed in this save", () => {
  const body = oneSignalBody({
    config: {
      appId: ` ${APP_ID} `,
      adminAppId: "",
      emailFromAddress: "bookings@ebaarhomes.com",
      emailFromName: " ",
      emailReplyTo: "",
      smsFrom: "+233241234567",
      smsFromOtp: "",
    },
    apiKey: "",
    adminApiKey: "",
    eventStreamToken: "",
    enabled: true,
  });
  assert.deepEqual(body, {
    config: {
      appId: APP_ID,
      adminAppId: null,
      emailFromAddress: "bookings@ebaarhomes.com",
      emailFromName: null,
      emailReplyTo: null,
      smsFrom: "+233241234567",
      smsFromOtp: null,
    },
    enabled: true,
  });
  assert.equal(providerSettingInput.onesignal.safeParse(body).success, true);
  const typed = oneSignalBody({
    config: {
      appId: APP_ID,
      adminAppId: "",
      emailFromAddress: "",
      emailFromName: "",
      emailReplyTo: "",
      smsFrom: "",
      smsFromOtp: "",
    },
    apiKey: ONESIGNAL_KEY,
    adminApiKey: "",
    eventStreamToken: "",
    enabled: false,
  });
  assert.deepEqual(typed.secrets, { apiKey: ONESIGNAL_KEY });
});

test("the AppStract save sends the signing secret only when one is typed", () => {
  const blank = settingBody("appstract_sms", {
    config: { senderId: "EbaarHomes" },
    apiKey: "",
    webhookSecret: "  ",
    enabled: true,
  });
  assert.deepEqual(blank, { config: { senderId: "EbaarHomes" }, enabled: true });
  const typed = settingBody("appstract_sms", {
    config: { senderId: "EbaarHomes" },
    apiKey: "",
    webhookSecret: "whsec_testsecret0000000000",
    enabled: true,
  });
  assert.deepEqual(typed.secrets, { webhookSecret: "whsec_testsecret0000000000" });
});

test("a stream token is 32 random bytes from crypto.getRandomValues, base64url without padding", () => {
  const calls: number[] = [];
  const source = {
    getRandomValues<T extends ArrayBufferView>(array: T): T {
      calls.push(array.byteLength);
      new Uint8Array(array.buffer, array.byteOffset, array.byteLength).fill(255);
      return array;
    },
  };
  const token = createStreamToken(source);
  assert.deepEqual(calls, [32]);
  assert.equal(token, `${"_".repeat(42)}8`);
  assert.equal(token.length, 43);
  const real = createStreamToken();
  assert.match(real, /^[A-Za-z0-9_-]{43}$/);
  assert.notEqual(real, createStreamToken());
});

/* ---- the Overview tab ---- */

test("the problem sentences are the fixed copy, in the API's order, and unknown codes are left out", () => {
  assert.equal(PROBLEM_SENTENCE.plunk_not_live, "Plunk is not live.");
  assert.equal(PROBLEM_SENTENCE.admin_app_missing, "Staff push needs the admin OneSignal app.");
  const route = {
    route: "ghana_sms" as const,
    primary: "onesignal" as const,
    fallback: "appstract_sms" as const,
    effective: "log" as const,
    problems: [
      "onesignal_ghana_unsupported",
      "not_a_code",
      "onesignal_sms_sender_missing",
    ] as never[],
  };
  assert.deepEqual(problemSentences(route), [
    "OneSignal does not list Ghana for SMS. Messages may fail.",
    "Add a OneSignal SMS sender.",
  ]);
});

test("the Overview tiles count sent messages, percent of final statuses and cost per currency", () => {
  const stats = {
    from: "2026-11-27",
    to: "2026-12-04",
    timezone: "Africa/Accra",
    byChannel: [
      {
        channel: "sms" as const,
        provider: "appstract_sms" as const,
        total: 10,
        delivered: 6,
        failed: 2,
        suppressed: 0,
        pending: 1,
        skipped: 1,
        deliveredViaRcs: 0,
        deliveredViaSms: 6,
        cost: [{ currency: "GHS", amountMinor: 120 }],
      },
      {
        channel: "email" as const,
        provider: "onesignal" as const,
        total: 4,
        delivered: 1,
        failed: 0,
        suppressed: 1,
        pending: 0,
        skipped: 0,
        deliveredViaRcs: 0,
        deliveredViaSms: 0,
        cost: [],
      },
    ],
  };
  const tiles = deliveryTiles(stats);
  assert.equal(tiles.sent, 13);
  assert.equal(tiles.final, 10);
  assert.equal(tiles.delivered, 7);
  assert.equal(tiles.percent, "70.0");
  assert.equal(tiles.notDelivered, 2);
  assert.deepEqual(plain(costLines(tiles.costs)), ["GHS 1.20"]);
});

test("with no final status the percent is absent, and no cost reads as GHS 0.00", () => {
  const empty = deliveryTiles({ from: "a", to: "b", timezone: "Africa/Accra", byChannel: [] });
  assert.equal(empty.percent, null);
  assert.equal(empty.sent, 0);
  assert.deepEqual(plain(costLines(empty.costs)), ["GHS 0.00"]);
  assert.deepEqual(
    plain(
      costLines([
        { currency: "GHS", amountMinor: 5 },
        { currency: "USD", amountMinor: 250 },
      ]),
    ),
    ["GHS 0.05", "$2.50"],
  );
});

test("the seven-day window is half-open and ends tomorrow", () => {
  assert.deepEqual(statsRange("2026-12-03"), { from: "2026-11-27", to: "2026-12-04" });
});

test("a webhook row reads No events yet, then a relative time", () => {
  const now = new Date("2026-12-03T10:00:00Z");
  assert.equal(lastEventText(null, now, "Africa/Accra"), "No events yet");
  assert.equal(lastEventText("2026-12-03T09:55:00Z", now, "Africa/Accra"), "5 min ago");
  assert.equal(lastEventText("2026-12-03T07:00:00Z", now, "Africa/Accra"), "3 h ago");
  assert.equal(effectiveTone("off"), "off");
  assert.equal(effectiveTone("log"), "log");
  assert.equal(effectiveTone("plunk"), "provider");
});

/* ---- tabs and access ---- */

test("an unknown or repeated tab reads as the Overview", () => {
  assert.equal(parseIntegrationTab(undefined), DEFAULT_TAB);
  assert.equal(parseIntegrationTab("routing"), "routing");
  assert.equal(parseIntegrationTab("delivery-log"), "delivery-log");
  assert.equal(parseIntegrationTab(["providers", "routing"]), "overview");
  assert.equal(parseIntegrationTab("providers"), "providers");
  assert.equal(tabHref("overview"), "/settings/integrations");
  assert.equal(
    tabHref("providers", "provider-onesignal"),
    "/settings/integrations?tab=providers#provider-onesignal",
  );
});

test("only owners edit, managers and admins read, and cleaners, maintenance and support never see the page", () => {
  assert.equal(integrationAccess("owner"), "edit");
  assert.equal(integrationAccess("admin"), "read");
  assert.equal(integrationAccess("manager"), "read");
  for (const role of ["support", "cleaner", "maintenance"] as const) {
    assert.equal(integrationAccess(role), "forbidden", role);
  }
});

/* ---- no native phone, select or date input in this feature ---- */

test("no native tel, select or date input and no shadow or hex colour remain in the integrations feature", async () => {
  const { readdirSync, readFileSync, statSync } = await import("node:fs");
  const { join } = await import("node:path");
  const root = new URL(".", import.meta.url).pathname;
  const files: string[] = [];
  const walk = (dir: string) => {
    for (const name of readdirSync(dir)) {
      const path = join(dir, name);
      if (statSync(path).isDirectory()) walk(path);
      else if (/\.tsx?$/.test(name) && !name.endsWith(".test.ts")) files.push(path);
    }
  };
  walk(root);
  assert.ok(files.length > 5);
  const forbidden = [
    /<select\b/,
    /type\s*[=:]\s*["']tel["']/,
    /type\s*[=:]\s*["']date/,
    /shadow-/,
    /#[0-9a-fA-F]{6}\b/,
  ];
  for (const file of files) {
    const text = readFileSync(file, "utf8");
    for (const pattern of forbidden) assert.equal(pattern.test(text), false, `${file}: ${pattern}`);
  }
});
