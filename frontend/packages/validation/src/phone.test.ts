import assert from "node:assert/strict";
import { test } from "node:test";

import {
  formatPhone,
  isGhanaMobile,
  matchesPrefix,
  optionalPhoneSchema,
  parsePhone,
  phoneCountries,
  phoneSchema,
} from "./phone.ts";

test("a Ghana mobile is +233 then 2 or 5 then eight digits; a landline is refused for SMS", () => {
  assert.equal(isGhanaMobile("+233241234567"), true);
  assert.equal(isGhanaMobile("+233201234567"), true);
  assert.equal(isGhanaMobile("+233551234567"), true);
  assert.equal(isGhanaMobile("+233301234567"), false, "030 is a landline");
  assert.equal(isGhanaMobile("+23324123456"), false, "one digit short");
  assert.equal(isGhanaMobile("+2332412345678"), false, "one digit long");
  assert.equal(isGhanaMobile("+447700900123"), false, "UK mobile");
  assert.equal(isGhanaMobile("024 123 4567"), false, "not E.164, so not a Ghana mobile");
});

test("Ghana numbers in the common formats all parse to the same E.164", () => {
  for (const raw of [
    "024 123 4567",
    "0241234567",
    "233241234567",
    "+233 24 123 4567",
    "+233241234567",
    "(024) 123-4567",
  ]) {
    const result = parsePhone(raw, "GH");
    assert.equal(result.ok, true, raw);
    if (!result.ok) continue;
    assert.equal(result.e164, "+233241234567", raw);
    assert.equal(result.country, "GH", raw);
  }
});

test("a number pasted in another country keeps its own country", () => {
  for (const raw of ["+44 7400 123456", "0044 7400 123456"]) {
    const result = parsePhone(raw, "GH");
    assert.equal(result.ok, true, raw);
    if (!result.ok) continue;
    assert.equal(result.country, "GB", raw);
    assert.equal(result.e164, "+447400123456", raw);
    assert.equal(result.national, "07400 123456", raw);
  }
  const us = parsePhone("+1 415 555 2671", "GH");
  assert.equal(us.ok, true);
  if (us.ok) assert.equal(us.country, "US");
});

test("bad input is refused with a design-tokens 9.4 reason and never throws", () => {
  const cases: Array<[string, string]> = [
    ["", "NOT_A_NUMBER"],
    ["abc", "NOT_A_NUMBER"],
    ["12", "TOO_SHORT"],
    ["+233 24", "TOO_SHORT"],
    ["+2332412345678", "TOO_LONG"],
    ["00", "NOT_A_NUMBER"],
    ["+0 123", "INVALID_COUNTRY"],
    ["1".repeat(20), "TOO_LONG"],
  ];
  for (const [raw, code] of cases) {
    let result: ReturnType<typeof parsePhone> | undefined;
    assert.doesNotThrow(() => {
      result = parsePhone(raw, "GH");
    }, raw);
    assert.equal(result?.ok, false, raw);
    if (result && !result.ok) assert.equal(result.code, code, raw);
  }
});

test("a number with the right length that is not a real number is 'invalid'", () => {
  const result = parsePhone("+233 10 123 4567", "GH");
  assert.equal(result.ok, false);
  if (!result.ok) assert.equal(result.code, "invalid");
});

test("the schema accepts E.164 only and refuses 12- and 14-digit strings", () => {
  assert.equal(phoneSchema.safeParse("+233241234567").success, true);
  assert.equal(phoneSchema.parse("+233241234567"), "+233241234567");
  assert.equal(phoneSchema.parse("+447400123456"), "+447400123456");
  assert.equal(phoneSchema.safeParse("233241234567").success, false, "12 digits, no plus");
  assert.equal(phoneSchema.safeParse("+2332412345678").success, false, "13 digits after plus");
  assert.equal(phoneSchema.safeParse("+23324123456789").success, false, "14 digits after plus");
  assert.equal(phoneSchema.safeParse("024 123 4567").success, false, "national format");
  assert.equal(phoneSchema.safeParse("").success, false, "empty is not a phone");
});

test("the optional schema accepts an empty string or E.164 and nothing else", () => {
  assert.equal(optionalPhoneSchema.parse(""), "");
  assert.equal(optionalPhoneSchema.parse("+233241234567"), "+233241234567");
  assert.equal(optionalPhoneSchema.safeParse("024 123 4567").success, false);
});

test("matchesPrefix compares the calling code of an E.164 number", () => {
  assert.equal(matchesPrefix("+233241234567", ["+233"]), true);
  assert.equal(matchesPrefix("+447400123456", ["+233"]), false);
  assert.equal(matchesPrefix("+14155552671", ["+1"]), true);
  assert.equal(matchesPrefix("+233241234567", ["+23"]), false, "+23 is not a calling code");
  assert.equal(matchesPrefix("not a number", ["+233"]), false);
});

test("formatPhone shows the international form and never throws", () => {
  assert.equal(formatPhone("+233241234567"), "+233 24 123 4567");
  assert.equal(formatPhone("not a number"), "not a number");
});

test("phoneCountries lists Ghana first with ISO code, dial code and English name", () => {
  const countries = phoneCountries();
  assert.deepEqual(countries[0], { iso: "GH", dial: "+233", name: "Ghana" });
  const uk = countries.find((country) => country.iso === "GB");
  assert.deepEqual(uk, { iso: "GB", dial: "+44", name: "United Kingdom" });
  assert.ok(countries.every((country) => country.dial.startsWith("+")));
});
