import assert from "node:assert/strict";
import { test } from "node:test";

import { capabilityFlags, NO_CAPABILITIES } from "./capability-rules.ts";

test("a failed or malformed capabilities answer offers no codes and no phone tab", () => {
  for (const body of [null, undefined, "ok", 5, []]) {
    assert.deepEqual(capabilityFlags(body), NO_CAPABILITIES, `read ${String(body)} as on`);
  }
  assert.equal(NO_CAPABILITIES.smsCodes, false);
  assert.deepEqual(NO_CAPABILITIES.smsCodeCountries, []);
});

test("the phone-code countries come from the API list", () => {
  const flags = capabilityFlags({
    emailCodes: true,
    smsCodes: true,
    smsCodeCountries: ["+233"],
    bookings: false,
    push: null,
  });
  assert.equal(flags.smsCodes, true);
  assert.equal(flags.emailCodes, true);
  assert.deepEqual(flags.smsCodeCountries, ["+233"]);
});

test("a list with a bad entry keeps only the calling codes", () => {
  const flags = capabilityFlags({
    smsCodes: true,
    smsCodeCountries: ["+233", "+44", "Ghana", 7, "+"],
  });
  assert.deepEqual(flags.smsCodeCountries, ["+233", "+44"]);
});

test("without a list, SMS codes default to Ghana as api.md section 32.10 says", () => {
  assert.deepEqual(capabilityFlags({ smsCodes: true }).smsCodeCountries, ["+233"]);
});

test("with SMS codes off the list is empty, whatever the body says", () => {
  const flags = capabilityFlags({ smsCodes: false, smsCodeCountries: ["+233"] });
  assert.equal(flags.smsCodes, false);
  assert.deepEqual(flags.smsCodeCountries, []);
});
