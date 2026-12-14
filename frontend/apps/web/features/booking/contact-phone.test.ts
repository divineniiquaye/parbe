import assert from "node:assert/strict";
import { test } from "node:test";

import { contactPhoneFrom } from "./contact-phone.ts";

test("a guest's contact phone is E.164 or nothing", () => {
  assert.deepEqual(contactPhoneFrom("+233241234567"), { ok: true, phone: "+233241234567" });
  assert.deepEqual(contactPhoneFrom(""), { ok: true, phone: undefined });
  assert.deepEqual(contactPhoneFrom(undefined), { ok: true, phone: undefined });
});

test("a typed or forged value that is not E.164 is refused with the Zod sentence", () => {
  for (const raw of ["abc", "024 123 4567", "+233 24 123 4567", "+2332412345678", "233241234567"]) {
    const result = contactPhoneFrom(raw);
    assert.equal(result.ok, false, `accepted ${raw}`);
    if (!result.ok) {
      assert.equal(
        result.message,
        "Enter a valid phone number, in international format such as +233 24 123 4567.",
      );
    }
  }
});
