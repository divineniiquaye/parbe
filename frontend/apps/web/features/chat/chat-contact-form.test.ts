import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { optionalPhoneSchema } from "@superhost/validation";

/*
 * The visitor's contact form (NT-05): its phone is the shared PhoneInput and only an E.164 number
 * is sent. The browser checks render the form; this file keeps the wiring from regressing, since the
 * web tests run in plain node without a DOM.
 */
const source = readFileSync(new URL("./components/chat-contact-form.tsx", import.meta.url), "utf8");

test("the contact form's phone is PhoneInput, not a native tel input", () => {
  assert.match(source, /PhoneInput,/);
  assert.match(source, /<PhoneInput\s/);
  // A native tel input is a JSX `<input>` or `<Input>` with `type="tel"`; the selector string is not one.
  assert.doesNotMatch(source, /<(Input|input)\b[^>]*type=(?:"tel"|\{"tel"\})/s);
});

test("the form sends the phone as E.164 only, through the shared refusal", () => {
  assert.match(source, /optionalPhoneSchema\.safeParse\(values\.phone/);
  assert.match(source, /setValue\("phone", value\.e164 \?\? ""/);
  assert.equal(optionalPhoneSchema.safeParse("+233241234567").success, true);
  assert.equal(optionalPhoneSchema.safeParse("").success, true, "no phone is allowed");
  for (const raw of ["abc", "024 123 4567", "+233 24 123 4567"]) {
    assert.equal(optionalPhoneSchema.safeParse(raw).success, false, `accepted ${raw}`);
  }
  const refusal = optionalPhoneSchema.safeParse("abc");
  assert.equal(
    refusal.success ? null : refusal.error.issues[0]?.message,
    "Enter a valid phone number, in international format such as +233 24 123 4567.",
  );
});
