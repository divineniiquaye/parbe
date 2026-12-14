import assert from "node:assert/strict";
import { test } from "node:test";

import {
  deliveryStatusLabel,
  describeResendError,
  emailStatusLabel,
  invitedNote,
} from "./invitation-email.ts";

test("a skipped or failed email is never reported as sent", () => {
  for (const status of ["skipped", "failed"] as const) {
    assert.match(emailStatusLabel(status), /^Email not sent/);
    assert.doesNotMatch(invitedNote(status, "a@example.com", "Cleaner"), /Invite sent/);
  }
  assert.equal(emailStatusLabel("skipped"), "Email not sent — log mode");
});

test("a sent or queued email reads as sent", () => {
  assert.equal(emailStatusLabel("sent"), "Invite sent");
  assert.equal(emailStatusLabel("queued"), "Invite sent");
  assert.match(invitedNote("sent", "a@example.com", "Cleaner"), /a@example\.com.*Cleaner/);
});

test("without a status the note claims nothing about an email", () => {
  const note = invitedNote(undefined, "a@example.com", "Cleaner");
  assert.doesNotMatch(note, /sent/i);
  assert.match(note, /sign up with this email/);
});

test("resend refusals become plain sentences", () => {
  assert.match(
    describeResendError({ status: 429, details: { retryAfterSeconds: 1800 } }) ?? "",
    /three times this hour\. Try again in 30 minutes\./,
  );
  assert.match(describeResendError({ status: 429 }) ?? "", /Try again later\./);
  assert.match(
    describeResendError({ status: 422, details: { rule: "invitation_not_pending" } }) ?? "",
    /Only a pending invitation/,
  );
  assert.equal(describeResendError({ status: 403 }), null);
});

test("a phone invitation is worded as a text, not an email", () => {
  assert.equal(deliveryStatusLabel("skipped", "sms"), "Text not sent — log mode");
  assert.equal(deliveryStatusLabel("sent", "sms"), "Invite sent");
  const note = invitedNote("sent", "+233241234567", "Cleaner", "sms");
  assert.match(note, /Invite sent to \+233241234567/);
  assert.match(note, /sign in with this number/);
  assert.doesNotMatch(note, /email/i);
});
