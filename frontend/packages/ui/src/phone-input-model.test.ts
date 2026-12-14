import assert from "node:assert/strict";
import { test } from "node:test";

import {
  countryItems,
  deleteBeforeSpace,
  evaluatePhone,
  filterCountryItems,
  formatAsYouType,
  normalisePhoneText,
  pastedPhone,
  phoneFromValue,
} from "./phone-input-model.ts";

const GHANA_SHORT = "This number is too short for Ghana.";
const GHANA_LONG = "This number is too long for Ghana.";
const GHANA_INVALID = "This is not a valid Ghana number.";
const DIGITS_ONLY = "Use digits only, for example 024 123 4567.";
const COUNTRY = "Choose the country for this number.";

test("bad input gives a design-tokens 9.4 message and never a value", () => {
  const cases: Array<[string, string]> = [
    ["abc", DIGITS_ONLY],
    ["12", GHANA_SHORT],
    ["+233 24", GHANA_SHORT],
    ["+2332412345678", GHANA_LONG],
    ["+0 123", COUNTRY],
    ["1".repeat(20), GHANA_LONG],
    ["+233 10 123 4567", GHANA_INVALID],
    ["00", DIGITS_ONLY],
  ];
  for (const [raw, message] of cases) {
    let result: ReturnType<typeof evaluatePhone> | undefined;
    assert.doesNotThrow(() => {
      result = evaluatePhone(raw, "GH", { required: true });
    }, raw);
    assert.equal(result?.valid, false, raw);
    assert.equal(result?.e164, null, raw);
    assert.equal(result?.message, message, raw);
  }
});

test("an empty required field asks for a number; an empty optional field is fine", () => {
  assert.deepEqual(evaluatePhone("", "GH", { required: true }), {
    e164: null,
    country: "GH",
    valid: false,
    message: "Enter a phone number.",
  });
  assert.deepEqual(evaluatePhone("   ", "GH", { required: false }), {
    e164: null,
    country: "GH",
    valid: true,
    message: null,
  });
});

test("a valid Ghana number is returned as E.164 only", () => {
  for (const raw of ["024 123 4567", "+233 24 123 4567", "233241234567"]) {
    assert.deepEqual(evaluatePhone(raw, "GH", { required: true }), {
      e164: "+233241234567",
      country: "GH",
      valid: true,
      message: null,
    });
  }
});

test("a number outside the allowed prefixes gets the caller's rule message", () => {
  const rules = {
    required: true,
    allowedPrefixes: ["+233"],
    countryRuleMessage: "SMS codes work for Ghana mobile numbers. Use email instead.",
  };
  const foreign = evaluatePhone("+447400123456", "GH", rules);
  assert.equal(foreign.valid, false);
  assert.equal(foreign.e164, null);
  assert.equal(foreign.message, rules.countryRuleMessage);
  assert.equal(evaluatePhone("024 123 4567", "GH", rules).valid, true);
});

test("typing is formatted live as national digits, with the country dial code kept", () => {
  assert.equal(formatAsYouType("0241234567", "GH"), "024 123 4567");
  assert.equal(formatAsYouType("024", "GH"), "024");
  assert.equal(formatAsYouType("+233241234567", "GH"), "+233 24 123 4567");
});

test("a stored E.164 value opens in its own country, shown nationally", () => {
  assert.deepEqual(phoneFromValue("+233241234567", "GB"), { country: "GH", text: "024 123 4567" });
  assert.deepEqual(phoneFromValue(null, "GH"), { country: "GH", text: "" });
});

test("backspace over a formatting space removes the digit before it", () => {
  assert.equal(deleteBeforeSpace("024 "), "02");
  assert.equal(deleteBeforeSpace("024"), null);
  assert.equal(deleteBeforeSpace(""), null);
});

test("a pasted number from another country switches the country and shows it nationally", () => {
  assert.deepEqual(pastedPhone("+44 7400 123456", "GH"), { country: "GB", text: "07400 123456" });
  assert.deepEqual(pastedPhone("0044 7400 123456", "GH"), { country: "GB", text: "07400 123456" });
  assert.deepEqual(pastedPhone("024 123 4567", "GH"), { country: "GH", text: "024 123 4567" });
});

test("00 at the start is read as + and separators are ignored", () => {
  assert.equal(normalisePhoneText(" 0044 7700 900123 "), "+44 7700 900123");
  assert.equal(normalisePhoneText("024 123 4567"), "024 123 4567");
});

test("country options put Ghana first, then alphabetical, and honour allowed prefixes", () => {
  const all = countryItems();
  assert.deepEqual(all[0], { iso: "GH", dial: "+233", name: "Ghana" });
  const names = all.slice(1).map((item) => item.name);
  assert.deepEqual(
    names,
    names.toSorted((a, b) => a.localeCompare(b, "en")),
  );
  assert.deepEqual(
    countryItems(["+233"]).map((item) => item.iso),
    ["GH"],
  );
  assert.ok(countryItems(["+1"]).some((item) => item.iso === "US"));
});

test("search matches the name, the ISO code or the dial code", () => {
  const all = countryItems();
  assert.ok(filterCountryItems(all, "ghana").some((item) => item.iso === "GH"));
  assert.ok(filterCountryItems(all, "+233").some((item) => item.iso === "GH"));
  assert.ok(filterCountryItems(all, "gb").some((item) => item.iso === "GB"));
  assert.ok(filterCountryItems(all, "+44").some((item) => item.iso === "GB"));
  assert.equal(filterCountryItems(all, "").length, all.length);
  assert.deepEqual(filterCountryItems(all, "zzzz"), []);
});
