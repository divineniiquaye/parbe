import assert from "node:assert/strict";
import { test } from "node:test";

import {
  callingCodeOf,
  phoneSubmitMessage,
  SMS_GHANA_MESSAGE,
  SMS_OTHER_MESSAGE,
  smsCodeNumber,
  smsCountryMessage,
} from "./phone-rules.ts";

const GHANA = ["+233"];

test("the country rule sentence is the design-tokens 9.4 one for each list", () => {
  assert.equal(
    smsCountryMessage(["+233"]),
    "SMS codes work for Ghana mobile numbers. Use email instead.",
  );
  assert.equal(SMS_GHANA_MESSAGE, "SMS codes work for Ghana mobile numbers. Use email instead.");
  assert.equal(smsCountryMessage(["+233", "+44"]), SMS_OTHER_MESSAGE);
  assert.equal(smsCountryMessage([]), SMS_OTHER_MESSAGE);
  assert.equal(
    SMS_OTHER_MESSAGE,
    "SMS codes are not available for this country. Use email instead.",
  );
});

test("a code is sent only to a Ghana mobile when the list is Ghana", () => {
  assert.equal(smsCodeNumber("+233241234567", GHANA), "+233241234567");
  assert.equal(smsCodeNumber("+233551234567", GHANA), "+233551234567");
  assert.equal(smsCodeNumber("+233301234567", GHANA), null, "a Ghana landline gets no SMS");
  assert.equal(smsCodeNumber("+447400123456", GHANA), null, "another country is refused");
  assert.equal(smsCodeNumber(null, GHANA), null, "an empty number is refused");
  assert.equal(smsCodeNumber("+447400123456", []), null, "an empty list refuses every number");
});

test("the calling code of a typed international number is read from the text", () => {
  assert.equal(callingCodeOf("+447700900123"), "+44");
  assert.equal(callingCodeOf("+44 7700 900123"), "+44");
  assert.equal(callingCodeOf("00233 24 123 4567"), "+233");
  assert.equal(callingCodeOf("+1 202 555 0100"), "+1");
  assert.equal(callingCodeOf("024 123 4567"), null, "a national number has no code");
  assert.equal(callingCodeOf("+"), null);
});

test("the phone-code tab refuses a typed +44 before any auth call, with the Ghana sentence", () => {
  // The PhoneInput reports a refused number as valid false with no E.164, and its own country stays Ghana.
  assert.equal(
    phoneSubmitMessage("+447700900123", { e164: null, country: "GH", valid: false }, GHANA),
    "SMS codes work for Ghana mobile numbers. Use email instead.",
  );
  assert.equal(
    phoneSubmitMessage(
      "+44 7400 123456",
      { e164: "+447400123456", country: "GB", valid: true },
      GHANA,
    ),
    "SMS codes work for Ghana mobile numbers. Use email instead.",
  );
});

test("an empty required phone gets the design-tokens 9.4 sentence", () => {
  assert.equal(
    phoneSubmitMessage("", { e164: null, country: "GH", valid: true }, GHANA),
    "Enter a phone number.",
  );
});

test("an incomplete Ghana number says the country's number is not valid", () => {
  assert.equal(
    phoneSubmitMessage("024 12", { e164: null, country: "GH", valid: false }, GHANA),
    "This is not a valid Ghana number.",
  );
});

test("a typed + with no country asks for the country, in the design-tokens sentence", () => {
  assert.equal(
    phoneSubmitMessage("+", { e164: null, country: "GH", valid: false }, GHANA),
    "Choose the country for this number.",
  );
});

test("a Ghana landline and a complete Ghana mobile are judged by the rule", () => {
  assert.equal(
    phoneSubmitMessage(
      "030 123 4567",
      { e164: "+233301234567", country: "GH", valid: true },
      GHANA,
    ),
    "SMS codes work for Ghana mobile numbers. Use email instead.",
  );
  assert.equal(
    phoneSubmitMessage(
      "024 123 4567",
      { e164: "+233241234567", country: "GH", valid: true },
      GHANA,
    ),
    null,
  );
  assert.equal(
    phoneSubmitMessage(
      "+233 24 123 4567",
      { e164: "+233241234567", country: "GH", valid: true },
      GHANA,
    ),
    null,
  );
});

test("a non-Ghana list accepts the countries it names", () => {
  assert.equal(
    phoneSubmitMessage("+44 7400 123456", { e164: "+447400123456", country: "GB", valid: true }, [
      "+233",
      "+44",
    ]),
    null,
  );
});
