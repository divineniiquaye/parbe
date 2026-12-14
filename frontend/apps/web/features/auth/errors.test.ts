import assert from "node:assert/strict";
import { test } from "node:test";

import { describeAuthError } from "./errors.ts";

test("a 429 names the wait for that endpoint", () => {
  assert.deepEqual(describeAuthError({ status: 429, code: "RATE_LIMITED" }, "password-sign-in"), {
    message: "Too many attempts. Try again in 60 seconds.",
    retrySeconds: 60,
  });
  assert.equal(
    describeAuthError({ status: 429 }, "password-reset").retrySeconds,
    300,
    "password reset is limited to 3 per 5 minutes",
  );
});

test("503 says codes are not set up, so a password is the way in", () => {
  const failure = describeAuthError({ status: 503 }, "email-code");
  assert.match(failure.message, /not set up/);
  assert.match(failure.message, /password/);
  assert.equal(failure.retrySeconds, undefined);
});

test("wrong, expired and exhausted codes each say what to do", () => {
  assert.match(
    describeAuthError({ status: 400, code: "INVALID_OTP" }, "verify-code").message,
    /wrong/,
  );
  assert.match(
    describeAuthError({ status: 400, code: "OTP_EXPIRED" }, "verify-code").message,
    /expired/,
  );
  assert.match(
    describeAuthError({ status: 403, code: "TOO_MANY_ATTEMPTS" }, "verify-code").message,
    /Too many wrong codes/,
  );
  assert.equal(
    describeAuthError({ status: 403, code: "TOO_MANY_ATTEMPTS" }, "verify-code").retrySeconds,
    undefined,
    "the attempts limit is not the rate limiter: no countdown",
  );
});

test("a 401 wrong password is a wrong password, not an ended session", () => {
  assert.deepEqual(
    describeAuthError({ status: 401, code: "INVALID_EMAIL_OR_PASSWORD" }, "password-sign-in"),
    { message: "That email and password do not match." },
  );
  assert.deepEqual(describeAuthError({ status: 401 }, "profile"), {
    message: "Your session has ended. Sign in again.",
  });
});

test("unknown failures never repeat server text", () => {
  assert.deepEqual(describeAuthError(null, "password-sign-in"), {
    message: "That did not work. Check the details and try again.",
  });
  assert.deepEqual(describeAuthError({ status: 500, message: "stack trace" }, "sms-code"), {
    message: "The code could not be sent. Try again in a moment.",
  });
  assert.deepEqual(describeAuthError("boom", "password-sign-up"), {
    message: "That did not work. Check the details and try again.",
  });
});
