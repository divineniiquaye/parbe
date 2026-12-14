import assert from "node:assert/strict";
import { test } from "node:test";

import {
  afterPasswordStep,
  type ChallengeRow,
  chooseChannel,
  CODE_TTL_MS,
  type ContactUser,
  decideSignIn,
  DeliveryFailed,
  type DeviceTrustStore,
  forgetTrustedDevices,
  hashCode,
  issueTrust,
  LOCK_MS,
  maskContact,
  type PasswordStep,
  RESEND_WAIT_MS,
  resendChallenge,
  settlePasswordSignIn,
  startChallenge,
  TRUST_MS,
  type TrustRow,
  verifyChallenge,
  type VerifyOutcome,
} from "./device-trust.ts";

const MINUTE = 60 * 1000;
const NOW = new Date("2026-12-02T12:00:00.000Z");
const SECRET = "s".repeat(32);

function at(ms: number): Date {
  return new Date(NOW.getTime() + ms);
}

function wrongTries(store: DeviceTrustStore, challengeId: string, moments: number[]) {
  return moments.reduce<Promise<VerifyOutcome[]>>(
    async (previous, ms) => [
      ...(await previous),
      await verifyChallenge(store, SECRET, { challengeId, code: "x", now: at(ms) }),
    ],
    Promise.resolve([]),
  );
}

function guest(patch: Partial<ContactUser> = {}): ContactUser {
  return {
    id: "user-a",
    email: "guest@example.com",
    emailVerified: true,
    phoneNumber: "+233241234567",
    phoneNumberVerified: true,
    newDeviceCode: true,
    ...patch,
  };
}

function memoryStore(users: ContactUser[] = [guest()]) {
  const challenges = new Map<string, ChallengeRow>();
  const trust: TrustRow[] = [];
  const userRows = new Map(users.map((user) => [user.id, user]));
  const store: DeviceTrustStore & {
    challenges: Map<string, ChallengeRow>;
    trust: TrustRow[];
  } = {
    challenges,
    trust,
    async findUser(userId) {
      return userRows.get(userId) ?? null;
    },
    async findChallenge(id) {
      return challenges.get(id) ?? null;
    },
    async listChallenges(userId) {
      return [...challenges.values()].filter((row) => row.userId === userId);
    },
    async saveChallenge(row) {
      challenges.set(row.id, { ...row });
    },
    async deleteChallenge(id) {
      return challenges.delete(id);
    },
    async findTrust(userId, tokenHash) {
      return trust.find((row) => row.userId === userId && row.tokenHash === tokenHash) ?? null;
    },
    async saveTrust(row) {
      trust.push({ ...row });
    },
    async touchTrust(id, when) {
      const row = trust.find((existing) => existing.id === id);
      if (row) row.lastUsedAt = when;
    },
    async setNewDeviceCode(userId, enabled) {
      const row = userRows.get(userId);
      if (row) userRows.set(userId, { ...row, newDeviceCode: enabled });
    },
    async deleteExpiredTrust(userId, now) {
      for (let index = trust.length - 1; index >= 0; index -= 1) {
        const row = trust[index];
        if (row?.userId === userId && row.expiresAt.getTime() <= now.getTime()) {
          trust.splice(index, 1);
        }
      }
    },
    async deleteTrustForUser(userId) {
      for (let index = trust.length - 1; index >= 0; index -= 1) {
        if (trust[index]?.userId === userId) trust.splice(index, 1);
      }
    },
  };
  return store;
}

function deliveries() {
  const sent: Array<{ channel: string; to: string; code: string }> = [];
  return {
    sent,
    deliver: async (channel: "email" | "sms", to: string, code: string) => {
      sent.push({ channel, to, code });
    },
  };
}

test("a wrong code is refused and counted, and no session is created", async () => {
  const store = memoryStore();
  const box = deliveries();
  const started = await startChallenge(
    store,
    { secret: SECRET, deliver: box.deliver },
    { user: guest(), channel: "email", now: NOW },
  );

  const wrong = box.sent[0]!.code === "000000" ? "111111" : "000000";
  const outcome = await verifyChallenge(store, SECRET, {
    challengeId: started.id,
    code: wrong,
    now: at(MINUTE),
  });

  assert.deepEqual(outcome, { kind: "wrong", attemptsLeft: 2 });
  assert.equal(store.challenges.get(started.id)?.attempts, 1);
});

test("the code expires five minutes after it was sent", async () => {
  const store = memoryStore();
  const box = deliveries();
  const started = await startChallenge(
    store,
    { secret: SECRET, deliver: box.deliver },
    { user: guest(), channel: "email", now: NOW },
  );

  const outcome = await verifyChallenge(store, SECRET, {
    challengeId: started.id,
    code: box.sent[0]!.code,
    now: at(CODE_TTL_MS + 1),
  });

  assert.equal(outcome.kind, "expired");
  assert.equal(CODE_TTL_MS, 5 * 60 * 1000);
});

test("the code is single use: a correct second try finds nothing", async () => {
  const store = memoryStore();
  const box = deliveries();
  const started = await startChallenge(
    store,
    { secret: SECRET, deliver: box.deliver },
    { user: guest(), channel: "email", now: NOW },
  );
  const code = box.sent[0]!.code;

  const first = await verifyChallenge(store, SECRET, {
    challengeId: started.id,
    code,
    now: at(MINUTE),
  });
  const second = await verifyChallenge(store, SECRET, {
    challengeId: started.id,
    code,
    now: at(2 * MINUTE),
  });

  assert.deepEqual(first, { kind: "ok", userId: "user-a", challengeId: started.id });
  assert.deepEqual(second, { kind: "missing" });
  assert.equal(store.challenges.has(started.id), false);
});

test("three wrong codes lock the challenge for ten minutes, even a right code is refused", async () => {
  const store = memoryStore();
  const box = deliveries();
  const started = await startChallenge(
    store,
    { secret: SECRET, deliver: box.deliver },
    { user: guest(), channel: "email", now: NOW },
  );
  const right = box.sent[0]!.code;

  const [, , third] = await wrongTries(store, started.id, [1, 2, 3]);
  assert.ok(third);

  assert.equal(third.kind, "locked");
  assert.equal((third as { lockedUntil: Date }).lockedUntil.getTime(), at(3 + LOCK_MS).getTime());
  assert.equal(LOCK_MS, 10 * 60 * 1000);

  const duringLock = await verifyChallenge(store, SECRET, {
    challengeId: started.id,
    code: right,
    now: at(MINUTE),
  });
  assert.equal(duringLock.kind, "locked");
  assert.equal(store.challenges.get(started.id)?.attempts, 3);
});

test("a locked challenge stays locked past its five minutes and then ends", async () => {
  const store = memoryStore();
  const box = deliveries();
  const started = await startChallenge(
    store,
    { secret: SECRET, deliver: box.deliver },
    { user: guest(), channel: "email", now: NOW },
  );
  await wrongTries(store, started.id, [1, 2, 3]);
  const afterFiveMinutes = await verifyChallenge(store, SECRET, {
    challengeId: started.id,
    code: box.sent[0]!.code,
    now: at(6 * MINUTE),
  });
  assert.equal(afterFiveMinutes.kind, "locked");

  const afterTheLock = await verifyChallenge(store, SECRET, {
    challengeId: started.id,
    code: box.sent[0]!.code,
    now: at(LOCK_MS + 4),
  });
  assert.equal(afterTheLock.kind, "expired");
});

test("while a challenge is locked, a new password sign-in starts no new code", async () => {
  const store = memoryStore();
  const box = deliveries();
  const started = await startChallenge(
    store,
    { secret: SECRET, deliver: box.deliver },
    { user: guest(), channel: "email", now: NOW },
  );
  await wrongTries(store, started.id, [1, 2, 3]);

  const decision = await decideSignIn(store, { user: guest(), trustToken: null, now: at(MINUTE) });
  assert.deepEqual(decision, { kind: "refuse", reason: "locked" });
});

test("a trusted browser skips the code for 30 days and not after", async () => {
  const store = memoryStore();
  const token = await issueTrust(store, { userId: "user-a", label: "Chrome on Windows", now: NOW });

  const inside = await decideSignIn(store, {
    user: guest(),
    trustToken: token.token,
    now: at(TRUST_MS - MINUTE),
  });
  const outside = await decideSignIn(store, {
    user: guest(),
    trustToken: token.token,
    now: at(TRUST_MS + MINUTE),
  });

  assert.equal(TRUST_MS, 30 * 24 * 60 * 60 * 1000);
  assert.deepEqual(inside, { kind: "session" });
  assert.equal(outside.kind, "code");
});

test("a trust cookie alone never signs anyone in: it is not a code, and no session comes back", async () => {
  const store = memoryStore();
  const token = await issueTrust(store, { userId: "user-a", label: "Chrome", now: NOW });

  // Presenting the trust token where the challenge id goes finds nothing.
  const outcome = await verifyChallenge(store, SECRET, {
    challengeId: token.token,
    code: "000000",
    now: at(MINUTE),
  });
  assert.deepEqual(outcome, { kind: "missing" });

  // A valid trust skips only the code step; the caller still needs the password it checked.
  const decision = await decideSignIn(store, {
    user: guest(),
    trustToken: token.token,
    now: at(MINUTE),
  });
  assert.deepEqual(decision, { kind: "session" });
});

test("another user's trust cookie does not apply", async () => {
  const store = memoryStore([guest(), guest({ id: "user-b", email: "other@example.com" })]);
  const token = await issueTrust(store, { userId: "user-b", label: "Safari", now: NOW });

  const decision = await decideSignIn(store, {
    user: guest(),
    trustToken: token.token,
    now: at(MINUTE),
  });
  assert.equal(decision.kind, "code");
});

test("a trust cookie that was never issued does not apply", async () => {
  const store = memoryStore();
  const decision = await decideSignIn(store, {
    user: guest(),
    trustToken: "forged-token-value",
    now: at(MINUTE),
  });
  assert.equal(decision.kind, "code");
});

test("the switch off means no code, with or without a trust cookie", async () => {
  const store = memoryStore();
  const off = guest({ newDeviceCode: false });
  assert.deepEqual(await decideSignIn(store, { user: off, trustToken: null, now: NOW }), {
    kind: "session",
  });
});

test("the switch on sends a code step from a device with no trust cookie", async () => {
  const store = memoryStore();
  assert.deepEqual(await decideSignIn(store, { user: guest(), trustToken: null, now: NOW }), {
    kind: "code",
    channel: "email",
  });
});

test("an SMS goes only to a Ghana mobile, and a non-Ghana number never gets one", () => {
  // Verified email wins.
  assert.equal(chooseChannel(guest()), "email");
  // Email not verified: a verified Ghana mobile.
  assert.equal(chooseChannel(guest({ emailVerified: false })), "sms");
  // Email not verified and a verified non-Ghana number: nothing to send to.
  assert.equal(chooseChannel(guest({ emailVerified: false, phoneNumber: "+447700900123" })), null);
  assert.equal(chooseChannel(guest({ emailVerified: false, phoneNumber: "+15555550123" })), null);
  // A Ghana number that was never verified is not a channel.
  assert.equal(chooseChannel(guest({ emailVerified: false, phoneNumberVerified: false })), null);
  // A placeholder address is never mailed.
  assert.equal(
    chooseChannel(
      guest({
        email: "phone-0123456789abcdef@phone.ebaar.invalid",
        emailVerified: true,
        phoneNumber: "+447700900123",
        phoneNumberVerified: true,
      }),
    ),
    null,
  );
});

test("startChallenge refuses to text a non-Ghana number even when asked", async () => {
  const store = memoryStore([guest({ phoneNumber: "+447700900123" })]);
  const box = deliveries();
  await assert.rejects(
    startChallenge(
      store,
      { secret: SECRET, deliver: box.deliver },
      { user: guest({ phoneNumber: "+447700900123" }), channel: "sms", now: NOW },
    ),
  );
  assert.equal(box.sent.length, 0);
  assert.equal(store.challenges.size, 0);
});

test("a delivery failure creates no challenge that could be used", async () => {
  const store = memoryStore();
  await assert.rejects(
    startChallenge(
      store,
      {
        secret: SECRET,
        deliver: async () => {
          throw new Error("provider said: code 123456 rejected");
        },
      },
      { user: guest(), channel: "email", now: NOW },
    ),
    (error: unknown) => error instanceof DeliveryFailed,
  );
  assert.equal(store.challenges.size, 0);
});

test("the code never appears in the challenge the browser receives, nor in an error", async () => {
  const store = memoryStore();
  const box = deliveries();
  const code = "482913";
  const started = await startChallenge(
    store,
    { secret: SECRET, deliver: box.deliver, code: () => code },
    { user: guest(), channel: "email", now: NOW },
  );

  assert.equal(box.sent[0]!.code, code);
  assert.equal(JSON.stringify(started).includes(code), false);
  const wrong = await verifyChallenge(store, SECRET, {
    challengeId: started.id,
    code: "000000",
    now: at(MINUTE),
  });
  assert.equal(JSON.stringify(wrong).includes(code), false);
});

test("the recipient is masked in the response: the full address never comes back", async () => {
  const store = memoryStore();
  const box = deliveries();
  const started = await startChallenge(
    store,
    { secret: SECRET, deliver: box.deliver },
    { user: guest(), channel: "email", now: NOW },
  );
  assert.equal(started.maskedTo, "g***@example.com");
  assert.equal(JSON.stringify(started).includes("guest@example.com"), false);
});

test("masking keeps the country code and the last two digits of a phone", () => {
  assert.equal(maskContact("sms", "+233241234567"), "+23324*****67");
  assert.equal(maskContact("email", "guest@example.com"), "g***@example.com");
});

test("resend waits 60 seconds, then the new code replaces the old one", async () => {
  const store = memoryStore();
  const box = deliveries();
  const deps = { secret: SECRET, deliver: box.deliver };
  const started = await startChallenge(store, deps, {
    user: guest(),
    channel: "email",
    now: NOW,
  });

  const early = await resendChallenge(store, deps, { challengeId: started.id, now: at(30_000) });
  assert.deepEqual(early, { kind: "wait", seconds: 30 });
  assert.equal(RESEND_WAIT_MS, 60_000);

  const late = await resendChallenge(store, deps, {
    challengeId: started.id,
    now: at(RESEND_WAIT_MS),
  });
  assert.equal(late.kind, "sent");
  const [first, second] = box.sent;
  assert.notEqual(first!.code, second!.code);

  const oldCode = await verifyChallenge(store, SECRET, {
    challengeId: started.id,
    code: first!.code,
    now: at(RESEND_WAIT_MS + 1),
  });
  // A replaced code is wrong, and it counts as an attempt against the new code.
  assert.equal(oldCode.kind, "wrong");
});

test("a locked challenge cannot be resent to", async () => {
  const store = memoryStore();
  const box = deliveries();
  const deps = { secret: SECRET, deliver: box.deliver };
  const started = await startChallenge(store, deps, { user: guest(), channel: "email", now: NOW });
  await wrongTries(store, started.id, [1, 2, 3]);
  const resent = await resendChallenge(store, deps, {
    challengeId: started.id,
    now: at(RESEND_WAIT_MS * 2),
  });
  assert.deepEqual(resent, { kind: "locked" });
  assert.equal(box.sent.length, 1);
});

test("a new password sign-in replaces an older challenge that is not locked", async () => {
  const store = memoryStore();
  const box = deliveries();
  const deps = { secret: SECRET, deliver: box.deliver };
  const first = await startChallenge(store, deps, { user: guest(), channel: "email", now: NOW });
  const second = await startChallenge(store, deps, {
    user: guest(),
    channel: "email",
    now: at(MINUTE),
  });

  assert.equal(store.challenges.has(first.id), false);
  assert.equal(store.challenges.has(second.id), true);
});

test("the code hash is bound to its challenge: the same code under another id does not match", () => {
  assert.notEqual(
    hashCode(SECRET, "challenge-one", "123456"),
    hashCode(SECRET, "challenge-two", "123456"),
  );
  assert.notEqual(
    hashCode(SECRET, "challenge-one", "123456"),
    hashCode("t".repeat(32), "challenge-one", "123456"),
  );
});

test("sign out of all sessions clears this user's trusted devices and no one else's", async () => {
  const store = memoryStore([guest(), guest({ id: "user-b", email: "other@example.com" })]);
  await issueTrust(store, { userId: "user-a", label: "Chrome", now: NOW });
  await issueTrust(store, { userId: "user-a", label: "Safari", now: NOW });
  await issueTrust(store, { userId: "user-b", label: "Firefox", now: NOW });

  await forgetTrustedDevices(store, "user-a");

  assert.equal(store.trust.filter((row) => row.userId === "user-a").length, 0);
  assert.equal(store.trust.filter((row) => row.userId === "user-b").length, 1);
});

function failingUserStore() {
  const store = memoryStore();
  store.findUser = async () => {
    throw new Error('column "newDeviceCode" does not exist');
  };
  return store;
}

test("a failure after the session exists becomes a generic refusal, and the session is removed", async () => {
  let removed = 0;
  const step = await settlePasswordSignIn(
    () =>
      afterPasswordStep(
        failingUserStore(),
        { secret: SECRET, deliver: async () => {} },
        {
          userId: "user-a",
          trustToken: null,
          now: NOW,
        },
      ),
    async () => {
      removed += 1;
    },
  );

  assert.equal(step.kind, "refuse");
  const body = (step as { error: { body: { code: string; message: string } } }).error.body;
  assert.equal(body.code, "CODE_UNAVAILABLE");
  assert.equal(body.message, "Sign-in is not available right now. Try again in a moment.");
  assert.equal(JSON.stringify(body).includes("column"), false, "the database text is not shown");
  assert.equal(removed, 1);
});

test("a failing removal does not turn the refusal into a leak: the caller still gets the refusal", async () => {
  const step = await settlePasswordSignIn(
    async () => {
      throw new Error("connection lost");
    },
    async () => {
      throw new Error("connection lost again");
    },
  );
  assert.equal(step.kind, "refuse");
});

test("a kept session is left alone: no removal runs when the switch is off", async () => {
  const store = memoryStore([guest({ newDeviceCode: false })]);
  let removed = 0;
  const step: PasswordStep = await settlePasswordSignIn(
    () =>
      afterPasswordStep(
        store,
        { secret: SECRET, deliver: async () => {} },
        {
          userId: "user-a",
          trustToken: null,
          now: NOW,
        },
      ),
    async () => {
      removed += 1;
    },
  );
  assert.deepEqual(step, { kind: "keep" });
  assert.equal(removed, 0);
});

test("a challenged step removes the session before any response is built", async () => {
  const store = memoryStore();
  const box = deliveries();
  let removed = 0;
  const step = await settlePasswordSignIn(
    () =>
      afterPasswordStep(
        store,
        { secret: SECRET, deliver: box.deliver },
        {
          userId: "user-a",
          trustToken: null,
          now: NOW,
        },
      ),
    async () => {
      removed += 1;
    },
  );
  assert.equal(step.kind, "challenge");
  assert.equal(removed, 1);
  assert.equal(box.sent.length, 1);
});

test("a user row that is missing is refused, never let through", async () => {
  const store = memoryStore([]);
  const step = await afterPasswordStep(
    store,
    { secret: SECRET, deliver: async () => {} },
    {
      userId: "nobody",
      trustToken: null,
      now: NOW,
    },
  );
  assert.equal(step.kind, "refuse");
});

test("a store failure while the challenge is saved refuses, and nothing usable is returned", async () => {
  const store = memoryStore();
  store.saveChallenge = async () => {
    throw new Error("disk full");
  };
  const box = deliveries();
  let removed = 0;
  const step = await settlePasswordSignIn(
    () =>
      afterPasswordStep(
        store,
        { secret: SECRET, deliver: box.deliver },
        {
          userId: "user-a",
          trustToken: null,
          now: NOW,
        },
      ),
    async () => {
      removed += 1;
    },
  );
  assert.equal(step.kind, "refuse");
  assert.equal(removed, 1);
});

async function captureOutput<T>(fn: () => Promise<T>): Promise<{ result: T; output: string }> {
  const chunks: string[] = [];
  const restore: Array<() => void> = [];
  const methods = ["log", "info", "warn", "error", "debug"] as const;
  for (const method of methods) {
    const original = console[method];
    console[method] = (...args: unknown[]) => {
      chunks.push(
        args.map((arg) => (typeof arg === "string" ? arg : JSON.stringify(arg))).join(" "),
      );
    };
    restore.push(() => {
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
    for (const undo of restore) undo();
    process.stdout.write = stdout;
    process.stderr.write = stderr;
  }
}

test("the code never appears in any log line, from sending through a wrong and a right try", async () => {
  const store = memoryStore();
  const code = "482913";
  const box = deliveries();
  const { output } = await captureOutput(async () => {
    const started = await startChallenge(
      store,
      { secret: SECRET, deliver: box.deliver, code: () => code },
      { user: guest(), channel: "email", now: NOW },
    );
    await verifyChallenge(store, SECRET, {
      challengeId: started.id,
      code: "000000",
      now: at(MINUTE),
    });
    return verifyChallenge(store, SECRET, { challengeId: started.id, code, now: at(2 * MINUTE) });
  });

  assert.equal(box.sent[0]?.code, code, "the code was sent");
  assert.equal(output.includes(code), false, "the code is in no log line");
});
