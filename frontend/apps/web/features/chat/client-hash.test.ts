import assert from "node:assert/strict";
import { test } from "node:test";

import { chatClientHash, clientIpFromHeaders, utcDate } from "./client-hash.ts";
import {
  CHAT_COOKIE,
  CHAT_COOKIE_MAX_AGE,
  clearVisitorCookie,
  ensureVisitorToken,
  isVisitorToken,
  visitorCookieOptions,
} from "./visitor.ts";

/*
 * api.md §21.2 and design-tokens.md §8.6. Negative first: a bad cookie is replaced, a missing
 * address never becomes an empty string, and the raw IP never appears in the hash.
 */

const SECRET = "0123456789abcdef0123456789abcdef";
const TOKEN = "A".repeat(43);

test("fixed X-Chat-Client vectors", () => {
  assert.equal(
    chatClientHash(SECRET, "2026-12-02", "203.0.113.9"),
    "6256ec3c74fd8771904f06b4d2cdaa74",
  );
  assert.equal(chatClientHash(SECRET, "2026-12-02", "unknown"), "862acbeeeeafe7e759dfa68f750211b8");
  assert.equal(
    chatClientHash(
      "308e65a395d9d695aaea5b0485e6ed240ba994b473905c72e1ee6eda199dac62",
      "2026-12-02",
      "unknown",
    ),
    "a8b0a53f0da17dfda2e1230f9f9db1df",
  );
});

test("the hash changes with the UTC date and the address", () => {
  const first = chatClientHash(SECRET, "2026-12-02", "203.0.113.9");
  assert.notEqual(first, chatClientHash(SECRET, "2026-12-03", "203.0.113.9"));
  assert.notEqual(first, chatClientHash(SECRET, "2026-12-02", "203.0.113.10"));
  assert.notEqual(
    first,
    chatClientHash("another-secret-another-secret-123", "2026-12-02", "203.0.113.9"),
  );
});

test("the hash is 32 lowercase hex characters and never carries the raw address", () => {
  const ip = "2001:db8::dead:beef";
  const hash = chatClientHash(SECRET, "2026-12-02", ip);
  assert.match(hash, /^[0-9a-f]{32}$/);
  assert.equal(hash.includes(ip), false);
  assert.equal(hash.includes("2001"), false);
  assert.equal(chatClientHash(SECRET, "2026-12-02", "203.0.113.9").length, 32);
});

function headerReader(values: Record<string, string>) {
  return { get: (name: string) => values[name] ?? null };
}

test("the client address is the first forwarded entry, then the real IP, then unknown", () => {
  assert.equal(
    clientIpFromHeaders(headerReader({ "x-forwarded-for": " 203.0.113.9 , 10.0.0.1" })),
    "203.0.113.9",
  );
  assert.equal(
    clientIpFromHeaders(headerReader({ "x-forwarded-for": "", "x-real-ip": "198.51.100.4" })),
    "198.51.100.4",
  );
  assert.equal(clientIpFromHeaders(headerReader({})), "unknown");
  assert.equal(clientIpFromHeaders(headerReader({ "x-forwarded-for": " , " })), "unknown");
});

test("the salt date is the UTC date", () => {
  assert.equal(utcDate(new Date("2026-12-02T23:59:59Z")), "2026-12-02");
  assert.equal(utcDate(new Date("2026-12-03T00:00:00Z")), "2026-12-03");
});

test("a missing or malformed eb_chat cookie is replaced, a valid one is kept", () => {
  let minted = 0;
  const generate = () => {
    minted += 1;
    return TOKEN;
  };
  assert.equal(ensureVisitorToken(undefined, generate), TOKEN);
  assert.equal(minted, 1);
  assert.equal(ensureVisitorToken("", generate), TOKEN);
  assert.equal(ensureVisitorToken("short", generate), TOKEN);
  assert.equal(ensureVisitorToken(`${TOKEN}!`, generate), TOKEN);
  assert.equal(ensureVisitorToken(TOKEN, generate), TOKEN);
  assert.equal(minted, 4);
  assert.equal(isVisitorToken(TOKEN), true);
  assert.equal(isVisitorToken(undefined), false);
});

test("the cookie is httpOnly, lax, path /, 30 days and secure outside development", () => {
  assert.deepEqual(visitorCookieOptions("development"), {
    httpOnly: true,
    secure: false,
    sameSite: "lax",
    path: "/",
    maxAge: CHAT_COOKIE_MAX_AGE,
  });
  for (const env of ["production", "preview", undefined, "Development"]) {
    assert.equal(visitorCookieOptions(env).secure, true);
  }
  assert.equal(CHAT_COOKIE_MAX_AGE, 60 * 60 * 24 * 30);
  assert.equal(visitorCookieOptions("production").httpOnly, true);
});

test("endChatSession's cookie helper deletes exactly the eb_chat cookie", () => {
  const deleted: { name: string; path: string }[] = [];
  let calls = 0;
  clearVisitorCookie({
    delete: (options) => {
      calls += 1;
      deleted.push(options);
    },
  });
  assert.equal(calls, 1);
  assert.deepEqual(deleted, [{ name: CHAT_COOKIE, path: "/" }]);
  assert.equal(CHAT_COOKIE, "eb_chat");
});
