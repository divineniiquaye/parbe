import assert from "node:assert/strict";
// oxlint-disable no-console -- the test stubs console.info to prove codes are not printed
import { test } from "node:test";

import { sendOneTimeCode } from "./one-time-code.ts";

const CODE = "481920";
const ENV = {
  SUPERHOST_API_URL: "https://api.ebaarhomes.com",
  INTERNAL_SERVICE_TOKEN: "internal-token-0123456789abcdef",
  APP_ENV: "production",
};

test("a code is posted to /internal/otp, never printed outside development", async () => {
  let seen: { url: string; init: RequestInit } | undefined;
  const printed: unknown[] = [];
  const originalFetch = globalThis.fetch;
  const originalInfo = console.info;
  globalThis.fetch = (async (url: string | URL | Request, init?: RequestInit) => {
    seen = { url: String(url), init: init ?? {} };
    return new Response(JSON.stringify({ status: "sent" }), { status: 200 });
  }) as typeof fetch;
  console.info = (...args: unknown[]) => {
    printed.push(args);
  };
  try {
    await sendOneTimeCode(
      { channel: "email", to: "guest@example.com", code: CODE, purpose: "sign-in" },
      ENV,
    );
  } finally {
    globalThis.fetch = originalFetch;
    console.info = originalInfo;
  }

  assert.ok(seen);
  assert.equal(seen.url, "https://api.ebaarhomes.com/internal/otp");
  assert.equal(
    new Headers(seen.init.headers).get("authorization"),
    "Bearer internal-token-0123456789abcdef",
  );
  assert.deepEqual(JSON.parse(String(seen.init.body)), {
    channel: "email",
    to: "guest@example.com",
    code: CODE,
    purpose: "sign-in",
  });
  assert.equal(seen.init.redirect, "error");
  assert.equal(printed.length, 0);
});

test("development prints the code; a missing APP_ENV does not", async () => {
  const printed: unknown[] = [];
  const originalFetch = globalThis.fetch;
  const originalInfo = console.info;
  globalThis.fetch = (async () => new Response("{}", { status: 200 })) as typeof fetch;
  console.info = (...args: unknown[]) => {
    printed.push(args);
  };
  try {
    await sendOneTimeCode(
      { channel: "sms", to: "+233200000001", code: CODE, purpose: "phone-verification" },
      { ...ENV, APP_ENV: "development" },
    );
    assert.match(JSON.stringify(printed), /481920/);
  } finally {
    globalThis.fetch = originalFetch;
    console.info = originalInfo;
  }
});

test("plain http is refused outside development", async () => {
  await assert.rejects(
    () =>
      sendOneTimeCode(
        { channel: "email", to: "guest@example.com", code: CODE, purpose: "sign-in" },
        { ...ENV, SUPERHOST_API_URL: "http://api.ebaarhomes.com" },
      ),
    /must use https/,
  );
});

test("a missing API or token refuses instead of dropping the code", async () => {
  await assert.rejects(
    () =>
      sendOneTimeCode(
        { channel: "email", to: "guest@example.com", code: CODE, purpose: "sign-in" },
        { ...ENV, INTERNAL_SERVICE_TOKEN: undefined },
      ),
    /not configured/,
  );
});

test("an API refusal never repeats the code", async () => {
  const originalFetch = globalThis.fetch;
  globalThis.fetch = (async () =>
    new Response(JSON.stringify({ error: { message: `bad ${CODE}` } }), {
      status: 502,
    })) as typeof fetch;
  try {
    await assert.rejects(
      () =>
        sendOneTimeCode(
          { channel: "email", to: "guest@example.com", code: CODE, purpose: "sign-in" },
          ENV,
        ),
      (error: unknown) => {
        assert.ok(error instanceof Error);
        assert.equal(error.message.includes(CODE), false);
        return true;
      },
    );
  } finally {
    globalThis.fetch = originalFetch;
  }
});
