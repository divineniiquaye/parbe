import assert from "node:assert/strict";
import { test } from "node:test";

import { contactInput } from "./contact.ts";

const valid = {
  name: "Ama Visitor",
  email: "ama@example.com",
  subject: "Booking a stay",
  message: "Is the Labone flat free from 18 to 21 December?",
};

test("a contact message needs a name, email, subject and a real message", () => {
  assert.equal(contactInput.safeParse(valid).success, true);
  assert.equal(contactInput.safeParse({ ...valid, phone: "024 555 1234" }).success, true);
  assert.equal(contactInput.safeParse({ ...valid, message: "hi" }).success, false);
  assert.equal(contactInput.safeParse({ ...valid, name: " " }).success, false);
  assert.equal(contactInput.safeParse({ ...valid, email: "not-an-email" }).success, false);
  assert.equal(contactInput.safeParse({ ...valid, subject: "" }).success, false);
});

test("the contact form refuses unknown fields and over-long input", () => {
  assert.equal(contactInput.safeParse({ ...valid, admin: true }).success, false);
  assert.equal(contactInput.safeParse({ ...valid, message: "x".repeat(4001) }).success, false);
});
