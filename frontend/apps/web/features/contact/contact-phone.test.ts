import assert from "node:assert/strict";
import { test } from "node:test";

import { contactPhoneFrom } from "./contact-phone.ts";

test("the contact form's phone is E.164 or nothing", () => {
  assert.deepEqual(contactPhoneFrom("+447400123456"), { ok: true, phone: "+447400123456" });
  assert.deepEqual(contactPhoneFrom(""), { ok: true, phone: undefined });
});

test("the contact form never sends a non-E.164 phone", () => {
  for (const raw of ["abc", "024 123 4567", "+44 7400 123456", "00447400123456"]) {
    const result = contactPhoneFrom(raw);
    assert.equal(result.ok, false, `accepted ${raw}`);
  }
});
