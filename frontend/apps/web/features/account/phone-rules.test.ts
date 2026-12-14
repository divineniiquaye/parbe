import assert from "node:assert/strict";
import { test } from "node:test";

import { accountMobile, GHANA_MOBILE_MESSAGE } from "./phone-rules.ts";

test("the account takes a Ghana mobile only, as E.164", () => {
  assert.equal(accountMobile("+233241234567"), "+233241234567");
  assert.equal(accountMobile("+233551234567"), "+233551234567");
});

test("a landline, another country or an empty field is refused", () => {
  assert.equal(accountMobile("+233301234567"), null);
  assert.equal(accountMobile("+447400123456"), null);
  assert.equal(accountMobile(null), null);
});

test("the refusal sentence names the Ghana rule and gives examples to copy", () => {
  assert.equal(
    GHANA_MOBILE_MESSAGE,
    "Use a Ghana mobile number, such as 024 123 4567 or +233 24 123 4567.",
  );
});
