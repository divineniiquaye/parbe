import assert from "node:assert/strict";
import { test } from "node:test";

import { forwardAuthRequest, proxyAuthRequest, tokensMatch } from "./proxy.ts";

const ENV = {
  BETTER_AUTH_URL: "https://app.ebaarhomes.com",
  AUTH_PROXY_TOKEN: "proxy-token-0123456789abcdef",
  APP_ENV: "production",
};

function request(path: string, headers: Record<string, string> = {}) {
  return new Request(`https://ebaarhomes.com${path}`, { headers });
}

test("the proxy token is compared in constant time and never guessed from absence", () => {
  assert.equal(tokensMatch(ENV.AUTH_PROXY_TOKEN, ENV.AUTH_PROXY_TOKEN), true);
  assert.equal(tokensMatch("nope", ENV.AUTH_PROXY_TOKEN), false);
  assert.equal(tokensMatch(null, ENV.AUTH_PROXY_TOKEN), false);
  assert.equal(tokensMatch("", undefined), false);
  assert.equal(tokensMatch("", ""), false);
});

test("the admin strips a client IP unless our proxy proves it", () => {
  const spoofed = forwardAuthRequest(
    request("/api/auth/sign-in/email", {
      "x-ebaar-client-ip": "203.0.113.9",
      "x-ebaar-proxy-token": "wrong",
    }),
    ENV,
  );
  assert.equal(spoofed.headers.get("x-ebaar-client-ip"), null);
  assert.equal(spoofed.headers.get("x-ebaar-proxy-token"), null);

  const trusted = forwardAuthRequest(
    request("/api/auth/sign-in/email", {
      "x-ebaar-client-ip": "203.0.113.9",
      "x-ebaar-proxy-token": ENV.AUTH_PROXY_TOKEN,
    }),
    ENV,
  );
  assert.equal(trusted.headers.get("x-ebaar-client-ip"), "203.0.113.9");
  assert.equal(trusted.headers.get("x-ebaar-proxy-token"), null);
});

test("the web proxy forwards only the allowed headers and its own token", async () => {
  let seen: { url: string; init: RequestInit } | undefined;
  const response = await proxyAuthRequest(
    request("/api/auth/sign-in/email?x=1", {
      cookie: "better-auth.session_token=t",
      origin: "https://ebaarhomes.com",
      "content-type": "application/json",
      "x-forwarded-for": "203.0.113.9, 10.0.0.1",
      "x-ebaar-proxy-token": "client-supplied",
      "x-ebaar-client-ip": "198.51.100.7",
      authorization: "Bearer must-not-travel",
    }),
    ENV,
    async (url, init) => {
      seen = { url: String(url), init: init ?? {} };
      return new Response("{}", { status: 200, headers: { "content-type": "application/json" } });
    },
  );

  assert.ok(seen);
  assert.equal(seen.url, "https://app.ebaarhomes.com/api/auth/sign-in/email?x=1");
  const headers = new Headers(seen.init.headers);
  assert.equal(headers.get("cookie"), "better-auth.session_token=t");
  assert.equal(headers.get("origin"), "https://ebaarhomes.com");
  assert.equal(headers.get("x-ebaar-client-ip"), "203.0.113.9");
  assert.equal(headers.get("x-ebaar-proxy-token"), ENV.AUTH_PROXY_TOKEN);
  assert.equal(headers.get("authorization"), null);
  assert.equal(seen.init.redirect, "manual");
  assert.equal(seen.init.cache, "no-store");
  assert.equal(response.status, 200);
});

test("a 302 and every Set-Cookie pass through untouched", async () => {
  const upstream = new Response(null, {
    status: 302,
    headers: [
      ["location", "https://ebaarhomes.com/account"],
      ["content-type", "text/plain"],
      ["set-cookie", "a=1; Domain=.ebaarhomes.com; Path=/; HttpOnly"],
      ["set-cookie", "b=2; Domain=.ebaarhomes.com; Path=/; HttpOnly"],
    ],
  });
  const response = await proxyAuthRequest(request("/api/auth/sign-out"), ENV, async () => upstream);

  assert.equal(response.status, 302);
  assert.equal(response.headers.get("location"), "https://ebaarhomes.com/account");
  assert.deepEqual(response.headers.getSetCookie(), [
    "a=1; Domain=.ebaarhomes.com; Path=/; HttpOnly",
    "b=2; Domain=.ebaarhomes.com; Path=/; HttpOnly",
  ]);
});

test("a missing auth host fails loudly instead of forwarding nowhere", async () => {
  await assert.rejects(
    () => proxyAuthRequest(request("/api/auth/jwks"), { ...ENV, BETTER_AUTH_URL: undefined }),
    /BETTER_AUTH_URL is not set/,
  );
});
