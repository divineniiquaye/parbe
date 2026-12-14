// oxlint-disable no-console -- the development path prints the code; these tests capture that line
import assert from "node:assert/strict";
import { afterEach, test } from "node:test";

import { sendOneTimeCode, setMailSender } from "./one-time-code.ts";

afterEach(() => setMailSender(undefined));

const MESSAGE = { to: "user@example.com", code: "123456", purpose: "email-verification" } as const;

test("a registered sender receives the code and the purpose, and nothing else", async () => {
  const sent: unknown[] = [];
  setMailSender(async (message) => {
    sent.push(message);
  });
  await sendOneTimeCode(MESSAGE, { APP_ENV: "production" });
  assert.deepEqual(sent, [MESSAGE]);
});

test("production refuses to send when no sender is registered", async () => {
  await assert.rejects(
    sendOneTimeCode(MESSAGE, { APP_ENV: "production" }),
    /no mail sender is registered/,
  );
  await assert.rejects(sendOneTimeCode(MESSAGE, {}), /no mail sender is registered/);
});

test("development with no sender prints the code and does not throw", async () => {
  const lines: string[] = [];
  const log = console.info;
  console.info = (...args: unknown[]) => {
    lines.push(args.map(String).join(" "));
  };
  try {
    await sendOneTimeCode(MESSAGE, { APP_ENV: "development" });
  } finally {
    console.info = log;
  }
  assert.equal(lines.length, 1);
  assert.match(lines[0] ?? "", /123456/);
});

test("a misspelt APP_ENV is production: nothing is printed, and a missing sender is an error", async () => {
  const log = console.info;
  let printed = false;
  console.info = () => {
    printed = true;
  };
  try {
    await assert.rejects(sendOneTimeCode(MESSAGE, { APP_ENV: "Development" }));
  } finally {
    console.info = log;
  }
  assert.equal(printed, false);
});
