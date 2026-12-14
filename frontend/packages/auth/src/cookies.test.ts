import assert from "node:assert/strict";
import { test } from "node:test";

import { getSessionCookie } from "better-auth/cookies";

import { legacyCookieCleanup, sessionCookieConfig } from "./cookies.ts";
import { isPlaceholderEmail, placeholderEmail } from "./placeholder.ts";

test("a placeholder address has the contract shape and is recognised", () => {
  const email = placeholderEmail();
  assert.match(email, /^phone-[0-9a-f]{16}@phone\.ebaar\.invalid$/);
  assert.equal(isPlaceholderEmail(email), true);
  assert.equal(isPlaceholderEmail(email.toUpperCase()), true);
  assert.equal(isPlaceholderEmail("guest@ebaarhomes.com"), false);
  assert.equal(isPlaceholderEmail("phone-abc@example.com"), false);
  assert.notEqual(email, placeholderEmail());
});

test("one session cookie config finds secure and host cookies", () => {
  const secure = new Headers({
    cookie: "__Secure-better-auth.session_token=secure-token; other=1",
  });
  const host = new Headers({ cookie: "better-auth.session_token=host-token" });
  assert.equal(getSessionCookie(secure, sessionCookieConfig), "secure-token");
  assert.equal(getSessionCookie(host, sessionCookieConfig), "host-token");
  assert.equal(getSessionCookie(new Headers(), sessionCookieConfig), null);
});

const SHARED = { AUTH_COOKIE_DOMAIN: ".ebaarhomes.com" };
const SESSION = "__Secure-better-auth.session_token";
const MARKER = "__Secure-ebaar.legacy_cookie_cleanup";

test("a session cookie sent twice expires the host-only copy and sets the loop guard", () => {
  assert.deepEqual(legacyCookieCleanup(`${SESSION}=stale; other=1; ${SESSION}=valid`, SHARED), [
    `${SESSION}=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Lax`,
    `${MARKER}=1; Max-Age=60; Path=/; Secure; HttpOnly; SameSite=Lax`,
  ]);
});

test("no expiry names a domain, so the domain cookie is never deleted", () => {
  const header = `${SESSION}=a; ${SESSION}=b`;
  for (const cookie of legacyCookieCleanup(header, SHARED) ?? []) {
    assert.doesNotMatch(cookie, /domain/i);
  }
});

test("every related auth cookie that is duplicated is expired, and nothing else", () => {
  const names = [
    SESSION,
    "__Secure-better-auth.session_data",
    "__Secure-better-auth.session_data.1",
    "__Secure-better-auth.account_data.0",
    "__Secure-better-auth.dont_remember",
  ];
  const header = [...names, ...names, "sh_org", "sh_org", "better-auth.other", "better-auth.other"]
    .map((name) => `${name}=x`)
    .join("; ");
  const expired = (legacyCookieCleanup(header, SHARED) ?? []).slice(0, -1);
  assert.deepEqual(
    expired.map((cookie) => cookie.slice(0, cookie.indexOf("="))),
    names,
  );
});

test("single cookies are left alone, also in both the secure and the local form", () => {
  const header = `${SESSION}=a; better-auth.session_token=b; __Secure-better-auth.session_data=c`;
  assert.equal(legacyCookieCleanup(header, SHARED), null);
  assert.equal(legacyCookieCleanup("other=1; other=2", SHARED), null);
  assert.equal(legacyCookieCleanup("", SHARED), null);
  assert.equal(legacyCookieCleanup(null, SHARED), null);
});

test("nothing happens without a shared cookie domain", () => {
  const header = `${SESSION}=a; ${SESSION}=b`;
  assert.equal(legacyCookieCleanup(header, {}), null);
  assert.equal(legacyCookieCleanup(header, { AUTH_COOKIE_DOMAIN: "  " }), null);
});

test("a client that still sends duplicates after the cleanup is not redirected again", () => {
  const first = legacyCookieCleanup(`${SESSION}=a; ${SESSION}=b`, SHARED) ?? [];
  const marker = first.at(-1)?.split(";")[0];
  assert.equal(legacyCookieCleanup(`${SESSION}=a; ${SESSION}=b; ${marker}`, SHARED), null);
});

test("local cookie names are expired without Secure and guarded the same way", () => {
  const header = "better-auth.session_token=a; better-auth.session_token=b";
  const cookies = legacyCookieCleanup(header, SHARED) ?? [];
  assert.deepEqual(cookies, [
    "better-auth.session_token=; Max-Age=0; Path=/; HttpOnly; SameSite=Lax",
    "ebaar.legacy_cookie_cleanup=1; Max-Age=60; Path=/; HttpOnly; SameSite=Lax",
  ]);
  assert.equal(legacyCookieCleanup(`${header}; ebaar.legacy_cookie_cleanup=1`, SHARED), null);
});
