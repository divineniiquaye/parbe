/*
 * The sign-in code, end to end through a real Better Auth instance (SEC-02). Each run creates its own
 * database on the Postgres named in AUTH_TEST_DATABASE_URL, migrates it with Better Auth's own
 * `runMigrations`, and drops it at the end. Without that variable the tests are skipped with the reason
 * printed. The codes are captured by a test deliverer and fixed by a test generator, so no provider is
 * contacted and the code is known to the assertions.
 */
// oxlint-disable no-console -- the log test captures console output on purpose

import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { after, before, test } from "node:test";

import { betterAuth } from "better-auth";
import { hashPassword } from "better-auth/crypto";
import { Client, Pool } from "pg";

import { authOptions } from "./options.ts";

const ADMIN_URL = process.env.AUTH_TEST_DATABASE_URL?.trim() ?? "";
const SKIP = ADMIN_URL
  ? false
  : "set AUTH_TEST_DATABASE_URL to a Postgres URL to run the sign-in tests (fresh database each run)";

const BASE = "http://localhost:3999";
const PASSWORD = "Sec02-Test-Password!";
const FIXED_CODE = "482913";
const SESSION = "better-auth.session_token";
const CHALLENGE = "better-auth.device_challenge";
const TRUST = "better-auth.device_trust";

interface Delivery {
  channel: string;
  to: string;
  code: string;
}

const deliveries: Delivery[] = [];
let failDeviceReads = false;
function buildAuth(options: ReturnType<typeof authOptions>) {
  return betterAuth(options);
}

let auth: ReturnType<typeof buildAuth>;
let db: Pool;
let deviceReads: Pool;
let admin: Client;
let databaseName = "";
let counter = 0;

before(async () => {
  if (SKIP) return;
  databaseName = `auth_sec02_${randomBytes(6).toString("hex")}`;
  admin = new Client({ connectionString: ADMIN_URL });
  await admin.connect();
  await admin.query(`CREATE DATABASE "${databaseName}"`);

  const url = new URL(ADMIN_URL);
  url.pathname = `/${databaseName}`;
  deviceReads = new Pool({ connectionString: url.toString() });
  // The device-code reads go through this wrapper, so a test can fail one after the session exists.
  const devicePool = {
    query: (text: string, values?: unknown[]) => {
      if (failDeviceReads && text.includes('"emailVerified", "phoneNumber"')) {
        return Promise.reject(new Error('column "newDeviceCode" does not exist'));
      }
      return deviceReads.query(text, values);
    },
  } as unknown as Pool;

  const options = authOptions(
    {
      BETTER_AUTH_URL: BASE,
      BETTER_AUTH_SECRET: randomBytes(32).toString("base64"),
      DATABASE_URL: url.toString(),
      APP_ENV: "development",
    },
    {
      deliverDeviceCode: async (channel, to, code) => {
        deliveries.push({ channel, to, code });
      },
      devicePool,
      generateDeviceCode: () => FIXED_CODE,
    },
  );
  auth = buildAuth(options);
  db = options.database;
  await (await auth.$context).runMigrations();
});

after(async () => {
  if (SKIP) return;
  await db.end();
  await deviceReads.end();
  await admin.query(`DROP DATABASE IF EXISTS "${databaseName}" WITH (FORCE)`);
  await admin.end();
});

async function createUser(switchOn: boolean) {
  counter += 1;
  const id = randomBytes(12).toString("hex");
  const email = `sec02-${counter}-${randomBytes(3).toString("hex")}@example.test`;
  await db.query(
    'INSERT INTO "user" ("id", "name", "email", "emailVerified", "newDeviceCode", "createdAt", "updatedAt") VALUES ($1, $2, $3, true, $4, now(), now())',
    [id, "Sec02 Test", email, switchOn],
  );
  await db.query(
    'INSERT INTO "account" ("id", "accountId", "providerId", "userId", "password", "createdAt", "updatedAt") VALUES ($1, $2, $3, $4, $5, now(), now())',
    [randomBytes(12).toString("hex"), id, "credential", id, await hashPassword(PASSWORD)],
  );
  return { id, email, ip: `10.42.${counter}.${(counter % 200) + 1}` };
}

function passwordSignIn(email: string, ip: string, cookie?: string): Promise<Response> {
  return auth.handler(
    new Request(`${BASE}/api/auth/sign-in/email`, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        origin: BASE,
        "x-forwarded-for": ip,
        ...(cookie ? { cookie } : {}),
      },
      body: JSON.stringify({ email, password: PASSWORD }),
    }),
  );
}

function verifyCode(challengeCookie: string, code: string, ip: string): Promise<Response> {
  return auth.handler(
    new Request(`${BASE}/api/auth/device-code/verify`, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        origin: BASE,
        "x-forwarded-for": ip,
        cookie: challengeCookie,
      },
      body: JSON.stringify({ code }),
    }),
  );
}

function setCookieNamed(response: Response, name: string): string | null {
  return response.headers.getSetCookie().find((line) => line.startsWith(`${name}=`)) ?? null;
}

function valueOf(line: string): string {
  return line.slice(line.indexOf("=") + 1).split(";")[0] ?? "";
}

function pairOf(line: string): string {
  return line.split(";")[0] ?? "";
}

function assertNoLiveSession(response: Response) {
  for (const line of response.headers.getSetCookie()) {
    if (line.startsWith(`${SESSION}=`)) {
      assert.equal(valueOf(line), "", "no response sets a live session cookie");
    }
  }
}

async function sessionCount(userId: string): Promise<number> {
  const result = await db.query<{ n: number }>(
    'SELECT count(*)::int AS n FROM "session" WHERE "userId" = $1',
    [userId],
  );
  return result.rows[0]?.n ?? 0;
}

async function captureOutput<T>(fn: () => Promise<T>): Promise<{ result: T; output: string }> {
  const chunks: string[] = [];
  const undo: Array<() => void> = [];
  for (const method of ["log", "info", "warn", "error", "debug"] as const) {
    const original = console[method];
    console[method] = (...args: unknown[]) => {
      chunks.push(
        args.map((arg) => (typeof arg === "string" ? arg : JSON.stringify(arg))).join(" "),
      );
    };
    undo.push(() => {
      console[method] = original;
    });
  }
  const stdout = process.stdout.write;
  const stderr = process.stderr.write;
  process.stdout.write = ((chunk: string | Uint8Array) => {
    chunks.push(String(chunk));
    return true;
  }) as typeof process.stdout.write;
  process.stderr.write = ((chunk: string | Uint8Array) => {
    chunks.push(String(chunk));
    return true;
  }) as typeof process.stderr.write;
  try {
    const result = await fn();
    return { result, output: chunks.join("\n") };
  } finally {
    for (const restore of undo) restore();
    process.stdout.write = stdout;
    process.stderr.write = stderr;
  }
}

test(
  "a challenged password sign-in ends with no session row, no session cookie and no token in the response",
  { skip: SKIP },
  async () => {
    const user = await createUser(true);
    const response = await passwordSignIn(user.email, user.ip);
    const body = (await response.json()) as Record<string, unknown>;

    assert.equal(response.status, 200);
    assert.equal(body.codeRequired, true);
    assert.equal("token" in body, false, "no token in the body");
    assert.equal("user" in body, false, "no user in the body");
    assertNoLiveSession(response);
    const challenge = setCookieNamed(response, CHALLENGE);
    assert.ok(challenge && valueOf(challenge) !== "", "the challenge cookie is set");
    assert.equal(await sessionCount(user.id), 0, "no session row remains");
  },
);

test(
  "a forced failure after the session exists refuses the sign-in and leaves no session",
  { skip: SKIP },
  async () => {
    const user = await createUser(true);
    failDeviceReads = true;
    let response: Response;
    try {
      response = await passwordSignIn(user.email, user.ip);
    } finally {
      failDeviceReads = false;
    }
    const body = (await response.json()) as { code: string; message: string };

    assert.equal(response.status, 503);
    assert.equal(body.code, "CODE_UNAVAILABLE");
    assert.equal(body.message, "Sign-in is not available right now. Try again in a moment.");
    assert.equal(
      JSON.stringify(body).includes("column"),
      false,
      "no database text reaches the body",
    );
    assertNoLiveSession(response);
    assert.equal(setCookieNamed(response, CHALLENGE), null, "no challenge is issued");
    assert.equal(await sessionCount(user.id), 0, "no session row remains");
  },
);

test(
  "the code never appears in a log line or a response, from the first sign-in to a right code",
  { skip: SKIP },
  async () => {
    const user = await createUser(true);
    const texts: string[] = [];

    const { output } = await captureOutput(async () => {
      const first = await passwordSignIn(user.email, user.ip);
      texts.push(await first.text(), first.headers.getSetCookie().join("\n"));
      const challenge = pairOf(setCookieNamed(first, CHALLENGE) ?? "");

      const wrong = await verifyCode(challenge, "000000", user.ip);
      texts.push(await wrong.text(), wrong.headers.getSetCookie().join("\n"));

      const right = await verifyCode(challenge, FIXED_CODE, user.ip);
      texts.push(await right.text(), right.headers.getSetCookie().join("\n"));
      assert.equal(right.status, 200, "the right code signs in");
    });

    assert.equal(deliveries.at(-1)?.code, FIXED_CODE, "the code was sent");
    const everything = [output, ...texts].join("\n");
    assert.equal(everything.includes(FIXED_CODE), false, "the code is in no log line or response");
  },
);

test("a locked challenge clears its cookie", { skip: SKIP }, async () => {
  const user = await createUser(true);
  const first = await passwordSignIn(user.email, user.ip);
  const challenge = pairOf(setCookieNamed(first, CHALLENGE) ?? "");

  await verifyCode(challenge, "000000", user.ip);
  await verifyCode(challenge, "000000", user.ip);
  const last = await verifyCode(challenge, "000000", user.ip);
  assert.equal(last.status, 429);
  assert.equal(((await last.json()) as { code: string }).code, "CODE_LOCKED");
  const cleared = setCookieNamed(last, CHALLENGE);
  assert.ok(cleared, "the locked response clears the challenge cookie");
  assert.equal(valueOf(cleared), "", "the cleared cookie holds no challenge");
});

test(
  "the right code signs in, sets the trust cookie, and the same browser is not asked again",
  { skip: SKIP },
  async () => {
    const user = await createUser(true);
    const first = await passwordSignIn(user.email, user.ip);
    const challenge = pairOf(setCookieNamed(first, CHALLENGE) ?? "");

    const verified = await verifyCode(challenge, FIXED_CODE, user.ip);
    assert.equal(verified.status, 200);
    const session = setCookieNamed(verified, SESSION);
    const trust = setCookieNamed(verified, TRUST);
    assert.ok(session && valueOf(session) !== "", "the session cookie is set");
    assert.ok(trust && valueOf(trust) !== "", "the trust cookie is set");
    assert.equal(await sessionCount(user.id), 1, "one session row exists after the right code");

    const again = await passwordSignIn(user.email, user.ip, pairOf(trust));
    const body = (await again.json()) as Record<string, unknown>;
    assert.equal(again.status, 200);
    assert.equal(body.codeRequired, undefined, "a trusted browser is not asked for a code");
    assert.ok(
      setCookieNamed(again, SESSION) && valueOf(setCookieNamed(again, SESSION) ?? "") !== "",
    );
  },
);

test(
  "with the switch off, a password sign-in creates the session and asks for no code",
  { skip: SKIP },
  async () => {
    const user = await createUser(false);
    const response = await passwordSignIn(user.email, user.ip);
    const body = (await response.json()) as Record<string, unknown>;

    assert.equal(response.status, 200);
    assert.equal(body.codeRequired, undefined);
    assert.ok(
      setCookieNamed(response, SESSION) && valueOf(setCookieNamed(response, SESSION) ?? "") !== "",
    );
    assert.equal(await sessionCount(user.id), 1);
  },
);
