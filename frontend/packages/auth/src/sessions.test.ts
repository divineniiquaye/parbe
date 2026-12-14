import assert from "node:assert/strict";
import { test } from "node:test";

import {
  type CallerSession,
  EXPIRED_SESSION_KEEP_MS,
  listOwnSessions,
  parseUserAgent,
  pgPurgeStore,
  PURGE_OTHER_LIMIT,
  purgeExpiredSessions,
  type PurgeStore,
  revokeAllOwnSessions,
  revokeOwnSession,
  SESSION_LIST_LIMIT,
  type SessionAccess,
  type StoredSession,
} from "./sessions.ts";

const DAY = 24 * 60 * 60 * 1000;
const NOW = new Date("2026-12-02T12:00:00.000Z");
const CHROME_WINDOWS =
  "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

function row(patch: Partial<StoredSession> & Pick<StoredSession, "id" | "userId">): StoredSession {
  return {
    token: `token-of-${patch.id}`,
    createdAt: new Date(NOW.getTime() - DAY),
    updatedAt: null,
    expiresAt: new Date(NOW.getTime() + 7 * DAY),
    ipAddress: null,
    userAgent: null,
    ...patch,
  };
}

class FakeAccess implements SessionAccess {
  readonly revoked: string[] = [];
  revokeAllCalls = 0;
  rows: StoredSession[];
  private readonly cookieSessionId: string | null;

  constructor(cookieSessionId: string | null, rows: StoredSession[]) {
    this.cookieSessionId = cookieSessionId;
    this.rows = rows;
  }

  async current(): Promise<CallerSession | null> {
    if (!this.cookieSessionId) return null;
    const found = this.rows.find((session) => session.id === this.cookieSessionId);
    if (!found || found.expiresAt.getTime() <= NOW.getTime()) return null;
    return { id: found.id, token: found.token, userId: found.userId };
  }

  async listForUser(userId: string): Promise<StoredSession[]> {
    return this.rows.filter((session) => session.userId === userId);
  }

  async revoke(token: string): Promise<void> {
    this.revoked.push(token);
    this.rows = this.rows.filter((session) => session.token !== token);
  }

  async revokeAll(): Promise<void> {
    this.revokeAllCalls += 1;
    const cookie = this.rows.find((session) => session.id === this.cookieSessionId);
    if (!cookie) return;
    this.rows = this.rows.filter((session) => session.userId !== cookie.userId);
  }
}

const ALICE = "user-alice";
const BOB = "user-bob";

test("another user's session is never listed", async () => {
  const access = new FakeAccess("alice-now", [
    row({ id: "alice-now", userId: ALICE }),
    row({ id: "bob-now", userId: BOB, ipAddress: "198.51.100.9", userAgent: CHROME_WINDOWS }),
  ]);
  const result = await listOwnSessions(access, NOW);
  assert.equal(result.ok, true);
  if (!result.ok) return;
  assert.deepEqual(
    result.data.sessions.map((session) => session.id),
    ["alice-now"],
  );
  assert.ok(!JSON.stringify(result).includes("198.51.100.9"), "another user's IP leaked");
});

test("revoking another user's session id is not found and revokes nothing", async () => {
  const access = new FakeAccess("alice-now", [
    row({ id: "alice-now", userId: ALICE }),
    row({ id: "bob-now", userId: BOB }),
  ]);
  const result = await revokeOwnSession(access, "bob-now");
  assert.equal(result.ok, false);
  assert.equal(result.ok ? "" : result.error, "not-found");
  assert.deepEqual(access.revoked, []);
  assert.equal(access.rows.length, 2);
});

test("the current session is flagged as this device and cannot be revoked one by one", async () => {
  const access = new FakeAccess("alice-now", [row({ id: "alice-now", userId: ALICE })]);
  const list = await listOwnSessions(access, NOW);
  assert.ok(list.ok && list.data.sessions[0]?.current === true);

  const result = await revokeOwnSession(access, "alice-now");
  assert.equal(result.ok, false);
  assert.equal(result.ok ? "" : result.error, "current-session");
  assert.deepEqual(access.revoked, []);
});

test("a missing cookie is signed out, never the list", async () => {
  const access = new FakeAccess(null, [row({ id: "alice-now", userId: ALICE })]);
  const result = await listOwnSessions(access, NOW);
  assert.equal(result.ok, false);
  assert.equal(result.ok ? "" : result.error, "signed-out");
  assert.equal("data" in result, false);
  assert.equal(JSON.stringify(result).includes("alice-now"), false);
});

test("a forged or expired cookie is signed out and cannot revoke anything", async () => {
  const forged = new FakeAccess("no-such-session", [row({ id: "alice-now", userId: ALICE })]);
  assert.equal((await listOwnSessions(forged, NOW)).ok, false);
  assert.equal((await revokeOwnSession(forged, "alice-now")).ok, false);
  assert.equal((await revokeAllOwnSessions(forged)).ok, false);
  assert.equal(forged.revokeAllCalls, 0);

  const expired = new FakeAccess("alice-old", [
    row({ id: "alice-old", userId: ALICE, expiresAt: new Date(NOW.getTime() - 1) }),
  ]);
  const result = await listOwnSessions(expired, NOW);
  assert.equal(result.ok ? "" : result.error, "signed-out");
});

test("sign out of all sessions revokes every session of the caller, including the current one", async () => {
  const access = new FakeAccess("alice-now", [
    row({ id: "alice-now", userId: ALICE }),
    row({ id: "alice-laptop", userId: ALICE }),
    row({ id: "bob-now", userId: BOB }),
  ]);
  const result = await revokeAllOwnSessions(access);
  assert.equal(result.ok, true);
  assert.equal(access.revokeAllCalls, 1);
  assert.deepEqual(
    access.rows.map((session) => session.id),
    ["bob-now"],
  );
});

test("the list is newest first, at most 20, and always keeps the current session", async () => {
  const rows = Array.from({ length: 25 }, (_, index) =>
    row({
      id: `alice-${index}`,
      userId: ALICE,
      createdAt: new Date(NOW.getTime() - (index + 1) * 60_000),
    }),
  );
  // The current session is the oldest of the 25, so a plain top-20 cut would drop it.
  const oldest = rows[24];
  assert.ok(oldest);
  const access = new FakeAccess(oldest.id, rows);

  const result = await listOwnSessions(access, NOW);
  assert.equal(result.ok, true);
  if (!result.ok) return;
  const sessions = result.data.sessions;
  assert.equal(sessions.length, SESSION_LIST_LIMIT);
  assert.ok(sessions.some((session) => session.current && session.id === oldest.id));
  const times = sessions.map((session) => Date.parse(session.signedInAt));
  assert.deepEqual(
    times,
    times.toSorted((a, b) => b - a),
  );
});

test("each listed session shows device, IP, signed-in time, last active or an em dash", async () => {
  const access = new FakeAccess("alice-now", [
    row({
      id: "alice-now",
      userId: ALICE,
      ipAddress: "203.0.113.7",
      userAgent: CHROME_WINDOWS,
      createdAt: new Date("2026-12-01T08:00:00.000Z"),
      updatedAt: new Date("2026-12-02T09:30:00.000Z"),
    }),
    row({
      id: "alice-laptop",
      userId: ALICE,
      userAgent: "curl/8.5.0",
      createdAt: new Date("2026-11-30T08:00:00.000Z"),
      updatedAt: null,
    }),
  ]);
  const result = await listOwnSessions(access, NOW);
  assert.equal(result.ok, true);
  if (!result.ok) return;
  const [current, other] = result.data.sessions;
  assert.deepEqual(current, {
    id: "alice-now",
    device: "Chrome on Windows",
    ipAddress: "203.0.113.7",
    signedInAt: "2026-12-01T08:00:00.000Z",
    lastActiveAt: "2026-12-02T09:30:00.000Z",
    current: true,
  });
  assert.equal(other?.device, "Unknown device");
  assert.equal(other?.ipAddress, null);
  assert.equal(other?.lastActiveAt, null);
  assert.equal(other?.current, false);
});

test("no session token is ever part of the list", async () => {
  const access = new FakeAccess("alice-now", [row({ id: "alice-now", userId: ALICE })]);
  const result = await listOwnSessions(access, NOW);
  assert.equal(JSON.stringify(result).includes("token-of-"), false);
});

test("expired sessions are not listed", async () => {
  const access = new FakeAccess("alice-now", [
    row({ id: "alice-now", userId: ALICE }),
    row({ id: "alice-gone", userId: ALICE, expiresAt: new Date(NOW.getTime() - 1000) }),
  ]);
  const result = await listOwnSessions(access, NOW);
  assert.ok(result.ok && result.data.sessions.map((session) => session.id).join() === "alice-now");
});

test("a store failure is a generic message, not the underlying error", async () => {
  const access = new FakeAccess("alice-now", [
    row({ id: "alice-now", userId: ALICE }),
    row({ id: "alice-laptop", userId: ALICE }),
  ]);
  access.revoke = async () => {
    throw new Error("connection string postgres://user:secret@db");
  };
  const failed = await revokeOwnSession(access, "alice-laptop");
  assert.equal(failed.ok, false);
  assert.equal(failed.ok ? "" : failed.error, "failed");
  assert.equal(JSON.stringify(failed).includes("secret"), false);
});

test("the user agent becomes a device label, and unknown agents read 'Unknown device'", () => {
  const cases: Array<[string | null, string]> = [
    [CHROME_WINDOWS, "Chrome on Windows"],
    [
      "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0",
      "Edge on Windows",
    ],
    [
      "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1",
      "Safari on iPhone",
    ],
    [
      "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/131.0.6778.73 Mobile/15E148 Safari/604.1",
      "Chrome on iPhone",
    ],
    [
      "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36",
      "Chrome on Android",
    ],
    [
      "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.1 Safari/605.1.15",
      "Safari on macOS",
    ],
    ["Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0", "Firefox on Linux"],
    ["curl/8.5.0", "Unknown device"],
    ["", "Unknown device"],
    [null, "Unknown device"],
  ];
  for (const [agent, label] of cases) {
    assert.equal(parseUserAgent(agent), label, `agent: ${agent}`);
  }
});

test("the 30-day line: a session expired 29 days ago stays, one expired 30 days and a minute ago goes", async () => {
  const sessions: StoredSession[] = [
    row({ id: "own-29", userId: ALICE, expiresAt: new Date(NOW.getTime() - 29 * DAY) }),
    row({
      id: "own-exact",
      userId: ALICE,
      expiresAt: new Date(NOW.getTime() - EXPIRED_SESSION_KEEP_MS),
    }),
    row({
      id: "own-31",
      userId: ALICE,
      expiresAt: new Date(NOW.getTime() - EXPIRED_SESSION_KEEP_MS - 60_000),
    }),
  ];
  const store = new MemoryPurge(sessions);
  const counts = await purgeExpiredSessions(store, ALICE, NOW);
  assert.deepEqual(counts, { own: 1, others: 0 });
  assert.deepEqual(store.rows.map((session) => session.id).toSorted(), ["own-29", "own-exact"]);
});

test("others: at most 200 expired sessions of other users per sign-in, and the caller's own are all removed", async () => {
  const old = new Date(NOW.getTime() - 40 * DAY);
  const others = Array.from({ length: 250 }, (_, index) =>
    row({ id: `bob-${index}`, userId: BOB, expiresAt: old }),
  );
  const own = Array.from({ length: 3 }, (_, index) =>
    row({ id: `alice-${index}`, userId: ALICE, expiresAt: old }),
  );
  const store = new MemoryPurge([...others, ...own]);
  const counts = await purgeExpiredSessions(store, ALICE, NOW);
  assert.deepEqual(counts, { own: 3, others: PURGE_OTHER_LIMIT });
  assert.equal(
    store.rows.filter((session) => session.userId === BOB).length,
    250 - PURGE_OTHER_LIMIT,
  );
  assert.equal(store.rows.filter((session) => session.userId === ALICE).length, 0);
});

test("the purge SQL takes the user, the cutoff and the cap as parameters, never as text", async () => {
  const calls: Array<{ text: string; values: unknown[] }> = [];
  const store = pgPurgeStore({
    async query(text, values) {
      calls.push({ text, values });
      return { rowCount: 0 };
    },
  });
  await purgeExpiredSessions(store, ALICE, NOW);
  assert.equal(calls.length, 2);
  const cutoff = new Date(NOW.getTime() - EXPIRED_SESSION_KEEP_MS);
  assert.deepEqual(calls[0]?.values, [ALICE, cutoff]);
  assert.deepEqual(calls[1]?.values, [ALICE, cutoff, PURGE_OTHER_LIMIT]);
  for (const call of calls) {
    assert.equal(call.text.includes(ALICE), false, "user id interpolated into SQL");
    assert.match(call.text, /\$1/);
  }
});

class MemoryPurge implements PurgeStore {
  rows: StoredSession[];

  constructor(rows: StoredSession[]) {
    this.rows = rows;
  }

  async deleteExpiredForUser(userId: string, expiredBefore: Date): Promise<number> {
    const before = this.rows.length;
    this.rows = this.rows.filter(
      (session) => !(session.userId === userId && session.expiresAt < expiredBefore),
    );
    return before - this.rows.length;
  }

  async deleteExpiredOthers(userId: string, expiredBefore: Date, limit: number): Promise<number> {
    let removed = 0;
    this.rows = this.rows.filter((session) => {
      const matches = session.userId !== userId && session.expiresAt < expiredBefore;
      if (matches && removed < limit) {
        removed += 1;
        return false;
      }
      return true;
    });
    return removed;
  }
}
