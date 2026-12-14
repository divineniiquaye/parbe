import assert from "node:assert/strict";
import { test } from "node:test";

import { getCookies } from "better-auth/cookies";

import { authOptions } from "./options.ts";

const BASE = {
  BETTER_AUTH_URL: "https://app.parbe.example",
  BETTER_AUTH_SECRET: "s".repeat(32),
  DATABASE_URL: "postgres://postgres:postgres@localhost:5433/parbe",
  WEB_ORIGINS: "https://parbe.example, https://www.parbe.example",
};

function options(patch: Record<string, string | undefined> = {}) {
  return authOptions({ ...BASE, ...patch });
}

test("there is one issuer and the web origins are trusted, not listed twice", () => {
  const opts = options({ WEB_ORIGINS: "https://parbe.example,https://app.parbe.example" });
  assert.equal(opts.baseURL, BASE.BETTER_AUTH_URL);
  assert.deepEqual(opts.trustedOrigins, [BASE.BETTER_AUTH_URL, "https://parbe.example"]);
});

test("sign-up never signs in, and an unverified email cannot sign in", () => {
  const opts = options();
  assert.equal(opts.emailAndPassword?.requireEmailVerification, true);
  assert.equal(opts.emailAndPassword?.autoSignIn, false);
  assert.equal(opts.emailAndPassword?.minPasswordLength, 10);
  assert.equal(opts.emailAndPassword?.maxPasswordLength, 128);
  assert.equal(opts.emailVerification?.autoSignInAfterVerification, true);
  assert.equal(opts.user?.changeEmail?.enabled, false);
});

test("the email-code and JWT plugins are mounted, nextCookies last", () => {
  const plugins = options().plugins ?? [];
  const ids: string[] = plugins.map((plugin) => plugin.id);
  for (const id of ["email-otp", "jwt"]) {
    assert.ok(ids.includes(id), `missing ${id}`);
  }
  assert.equal(ids.at(-1), "next-cookies");

  const emailOtp = plugins.find((plugin) => plugin.id === "email-otp") as
    | { options?: { changeEmail?: { enabled?: boolean } } }
    | undefined;
  assert.equal(emailOtp?.options?.changeEmail?.enabled, true);
});

test("secure cookies outside development, host cookies locally", () => {
  const production = options();
  assert.equal(production.advanced?.useSecureCookies, true);
  assert.equal(production.advanced?.crossSubDomainCookies?.enabled, false);
  assert.equal(getCookies(production).sessionToken.name, "__Secure-better-auth.session_token");

  const development = options({ APP_ENV: "development" });
  assert.equal(development.advanced?.useSecureCookies, false);
  assert.equal(getCookies(development).sessionToken.name, "better-auth.session_token");
});

test("the cookie domain is shared only when configured", () => {
  const opts = options({ AUTH_COOKIE_DOMAIN: ".parbe.example" });
  assert.deepEqual(opts.advanced?.crossSubDomainCookies, {
    enabled: true,
    domain: ".parbe.example",
  });
});

test("per-IP limits come from the proxy header first, then forwarded-for", () => {
  assert.deepEqual(options().advanced?.ipAddress?.ipAddressHeaders, [
    "x-parbe-client-ip",
    "x-forwarded-for",
  ]);
});

test("rate limits use the database and the plan's buckets", () => {
  const rate = options().rateLimit;
  assert.equal(rate?.storage, "database");
  assert.equal(rate?.window, 60);
  assert.equal(rate?.max, 100);
  const rules = rate?.customRules ?? {};
  assert.deepEqual(rules["/sign-in/email"], { window: 60, max: 5 });
  assert.deepEqual(rules["/sign-up/email"], { window: 60, max: 3 });
  assert.deepEqual(rules["/email-otp/send-verification-otp"], { window: 60, max: 3 });
  assert.deepEqual(rules["/email-otp/request-email-change"], { window: 60, max: 3 });
  assert.deepEqual(rules["/email-otp/*"], { window: 60, max: 10 });
  assert.deepEqual(rules["/forget-password/*"], { window: 300, max: 3 });
  assert.deepEqual(rules["/forget-password"], { window: 300, max: 3 });
  assert.deepEqual(rules["/request-password-reset"], { window: 300, max: 3 });
  assert.deepEqual(rules["/email-otp/request-password-reset"], { window: 300, max: 3 });
});
