import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { phoneSchema, reservationInput } from "@superhost/validation";

import {
  GHANA_PHONE_MESSAGE,
  GHANA_PREFIXES,
  guestPhoneField,
  guestPhoneSave,
  invitePhoneNumber,
  PHONE_FORMAT_MESSAGE,
  SMS_SIGN_IN_MESSAGE,
  smsCodeNumber,
  storedGuestPhone,
} from "./phone-rules.ts";

test("a phone code goes only to a Ghana mobile: a landline, another country or a local format is refused", () => {
  assert.equal(smsCodeNumber("+233241234567"), "+233241234567");
  assert.equal(smsCodeNumber("+233551234567"), "+233551234567");
  assert.equal(smsCodeNumber("+233301234567"), null, "030 is a Ghana landline");
  assert.equal(smsCodeNumber("+447700900123"), null, "UK mobile");
  assert.equal(smsCodeNumber("024 123 4567"), null, "not E.164, so nothing is sent");
  assert.equal(smsCodeNumber(""), null);
  assert.equal(smsCodeNumber(null), null);
  assert.equal(smsCodeNumber(undefined), null);
});

test("an invitation by phone stays on +233 only, and a non-Ghana number is refused before any call", () => {
  assert.deepEqual(GHANA_PREFIXES, ["+233"]);
  assert.equal(invitePhoneNumber("+233241234567"), "+233241234567");
  assert.equal(
    invitePhoneNumber("+233301234567"),
    "+233301234567",
    "invites keep the +233 rule only",
  );
  assert.equal(invitePhoneNumber("+447700900123"), null);
  assert.equal(invitePhoneNumber("+1 415 555 2671"), null);
  assert.equal(invitePhoneNumber(""), null);
  assert.equal(invitePhoneNumber("024 123 4567"), null);
});

test("the invite and settings refusal sentence is the existing Ghana sentence, word for word", () => {
  assert.equal(
    GHANA_PHONE_MESSAGE,
    "Use a Ghana mobile number, such as 024 123 4567 or +233 24 123 4567.",
  );
});

test("the admin sign-in sentence is the design-tokens 9.4 sentence, word for word", () => {
  assert.equal(SMS_SIGN_IN_MESSAGE, "SMS codes work for Ghana mobile numbers. Use email instead.");
});

test("a stored guest phone the field cannot parse is shown empty, and a valid one is shown as stored", () => {
  assert.equal(storedGuestPhone("abc"), null);
  assert.equal(storedGuestPhone("+233241234567"), "+233241234567");
  assert.equal(storedGuestPhone("024 123 4567"), "024 123 4567");
  assert.equal(storedGuestPhone(null), null);
  assert.equal(storedGuestPhone(""), null);
});

test("a reservation with an unparseable stored guest phone keeps it on a notes-only edit", () => {
  // The phone field was never touched, so the save leaves the key out and the API keeps the stored value.
  const save = guestPhoneSave({ stored: "abc", edited: false, e164: null, valid: true });
  assert.equal("guestPhone" in save, false);
});

test("an untouched valid stored phone is also left out of the save", () => {
  const save = guestPhoneSave({ stored: "+233241234567", edited: false, e164: null, valid: true });
  assert.equal("guestPhone" in save, false);
});

test("a typed valid number is sent as E.164, and a cleared field clears a parseable number only", () => {
  assert.deepEqual(
    guestPhoneSave({ stored: null, edited: true, e164: "+233241234567", valid: true }),
    { guestPhone: "+233241234567" },
  );
  assert.deepEqual(
    guestPhoneSave({ stored: "+233241234567", edited: true, e164: null, valid: true }),
    { guestPhone: null },
  );
  assert.deepEqual(
    guestPhoneSave({ stored: "abc", edited: true, e164: null, valid: true }),
    {},
    "a cleared field over an unparseable stored number keeps that number",
  );
});

test("a field holding text that is not a number sends nothing", () => {
  assert.deepEqual(guestPhoneSave({ stored: null, edited: true, e164: null, valid: false }), {});
});

test("the guest phone on a reservation is E.164 or empty, and 'abc' is refused by the server schema", () => {
  const stay = {
    listingId: "3f2504e0-4f89-41d3-9a0c-0305e82c3301",
    guestName: "Ama Mensah",
    checkIn: "2027-01-10",
    checkOut: "2027-01-12",
  };
  const schema = reservationInput.and(guestPhoneField);

  assert.equal(schema.safeParse({ ...stay, guestPhone: "+233241234567" }).success, true);
  assert.equal(
    schema.safeParse({ ...stay, guestPhone: "" }).success,
    true,
    "optional: empty is fine",
  );
  assert.equal(schema.safeParse({ ...stay, guestPhone: null }).success, true);
  assert.equal(schema.safeParse({ ...stay }).success, true, "absent is fine");

  const refused = schema.safeParse({ ...stay, guestPhone: "abc" });
  assert.equal(refused.success, false);
  if (refused.success) return;
  const issue = refused.error.issues.find((item) => item.path.join(".") === "guestPhone");
  assert.equal(issue?.message, PHONE_FORMAT_MESSAGE);

  assert.equal(
    schema.safeParse({ ...stay, guestPhone: "024 123 4567" }).success,
    false,
    "not E.164",
  );
});

test("the refusal sentence the forms show is the sentence the Zod phone schema gives", () => {
  const issue = phoneSchema.safeParse("abc");
  assert.equal(issue.success, false);
  if (issue.success) return;
  assert.equal(issue.error.issues[0]?.message, PHONE_FORMAT_MESSAGE);
});

/* Every .ts and .tsx file under apps/admin, except this test, dependencies and build output. */
function adminSources(dir: string): string[] {
  const found: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (["node_modules", ".next", ".vercel"].includes(entry.name)) continue;
    const path = join(dir, entry.name);
    if (entry.isDirectory()) found.push(...adminSources(path));
    else if (/\.tsx?$/.test(entry.name) && !entry.name.endsWith(".test.ts")) found.push(path);
  }
  return found;
}

test("no admin form has a native tel input, and only the shared ui and validation packages read libphonenumber-js", () => {
  const admin = fileURLToPath(new URL("../../", import.meta.url));
  const offenders: string[] = [];
  for (const file of adminSources(admin)) {
    const source = readFileSync(file, "utf8");
    if (/type=(["'])tel\1|type=\{\s*["']tel["']\s*\}/.test(source)) {
      offenders.push(`native tel input: ${relative(admin, file)}`);
    }
    if (source.includes("libphonenumber-js")) {
      offenders.push(`libphonenumber-js import: ${relative(admin, file)}`);
    }
  }
  assert.deepEqual(offenders, []);
});
