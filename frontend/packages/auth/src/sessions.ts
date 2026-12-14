/*
 * Your sessions (SEC-01; data-model.md §9.1). One session store serves the web account and the
 * admin settings: Better Auth's `session` table, read and revoked through Better Auth. No custom
 * table, and nothing here logs a token, a cookie, an IP address or a user agent.
 *
 * Every function takes a `SessionAccess`, so the rules (own sessions only, the current session is
 * never revoked one by one, a missing cookie is signed out) are tested without a database.
 * `createSessionAccess` is the only place that calls Better Auth.
 */

import type { createAuth } from "./options.ts";

const DAY_MS = 24 * 60 * 60 * 1000;

export const SESSION_LIST_LIMIT = 20;
export const EXPIRED_SESSION_KEEP_MS = 30 * DAY_MS;
export const PURGE_OTHER_LIMIT = 200;

const UNKNOWN_DEVICE = "Unknown device";

export interface StoredSession {
  readonly id: string;
  readonly token: string;
  readonly userId: string;
  readonly createdAt: Date;
  readonly updatedAt: Date | null;
  readonly expiresAt: Date;
  readonly ipAddress: string | null;
  readonly userAgent: string | null;
}

export interface CallerSession {
  readonly id: string;
  readonly token: string;
  readonly userId: string;
}

export interface OwnSession {
  readonly id: string;
  readonly device: string;
  readonly ipAddress: string | null;
  readonly signedInAt: string;
  readonly lastActiveAt: string | null;
  readonly current: boolean;
}

export interface SessionAccess {
  current(): Promise<CallerSession | null>;
  listForUser(userId: string): Promise<StoredSession[]>;
  revoke(token: string): Promise<void>;
  revokeAll(): Promise<void>;
}

export type SessionError = "signed-out" | "not-found" | "current-session" | "failed";

export type SessionsResult<T = null> =
  | { readonly ok: true; readonly data: T }
  | { readonly ok: false; readonly error: SessionError; readonly message: string };

const MESSAGES: Record<SessionError, string> = {
  "signed-out": "Sign in again to see your sessions.",
  "not-found": "That session has already ended. Refresh the list and try again.",
  "current-session": "This is the device you are using. Use Sign out to end it.",
  failed: "We could not change your sessions. Try again in a moment.",
};

function fail(error: SessionError): SessionsResult<never> {
  return { ok: false, error, message: MESSAGES[error] };
}

export async function listOwnSessions(
  access: SessionAccess,
  now: Date = new Date(),
): Promise<SessionsResult<{ sessions: OwnSession[] }>> {
  try {
    const caller = await access.current();
    if (!caller) return fail("signed-out");
    const rows = await access.listForUser(caller.userId);
    return { ok: true, data: { sessions: ownView(rows, caller, now) } };
  } catch {
    return fail("failed");
  }
}

export async function revokeOwnSession(
  access: SessionAccess,
  sessionId: string,
): Promise<SessionsResult> {
  try {
    const caller = await access.current();
    if (!caller) return fail("signed-out");
    if (sessionId === caller.id) return fail("current-session");
    const target = (await access.listForUser(caller.userId)).find(
      (session) => session.id === sessionId && session.userId === caller.userId,
    );
    if (!target) return fail("not-found");
    await access.revoke(target.token);
    return { ok: true, data: null };
  } catch {
    return fail("failed");
  }
}

export async function revokeAllOwnSessions(access: SessionAccess): Promise<SessionsResult> {
  try {
    const caller = await access.current();
    if (!caller) return fail("signed-out");
    await access.revokeAll();
    return { ok: true, data: null };
  } catch {
    return fail("failed");
  }
}

function ownView(rows: StoredSession[], caller: CallerSession, now: Date): OwnSession[] {
  const live = rows
    .filter(
      (session) => session.userId === caller.userId && session.expiresAt.getTime() > now.getTime(),
    )
    .toSorted((a, b) => b.createdAt.getTime() - a.createdAt.getTime());

  // The current session is kept even when it is older than the twenty newest (it stays last, so the
  // list is still newest first).
  let shown = live.slice(0, SESSION_LIST_LIMIT);
  const mine = live.find((session) => session.id === caller.id);
  if (mine && !shown.includes(mine)) {
    shown = [...live.slice(0, SESSION_LIST_LIMIT - 1), mine];
  }

  return shown.map((session) => ({
    id: session.id,
    device: parseUserAgent(session.userAgent),
    ipAddress: session.ipAddress,
    signedInAt: session.createdAt.toISOString(),
    lastActiveAt: session.updatedAt ? session.updatedAt.toISOString() : null,
    current: session.id === caller.id,
  }));
}

export function parseUserAgent(agent: string | null | undefined): string {
  if (!agent) return UNKNOWN_DEVICE;
  const browser = browserName(agent);
  const system = systemName(agent);
  if (browser && system) return `${browser} on ${system}`;
  return browser ?? system ?? UNKNOWN_DEVICE;
}

function browserName(ua: string): string | null {
  // Order matters: Edge, Opera, Samsung and Chrome-on-iOS all also contain "Chrome/" or "Safari/".
  if (/Edg(e|A|iOS)?\//.test(ua)) return "Edge";
  if (/OPR\/|Opera/.test(ua)) return "Opera";
  if (/SamsungBrowser\//.test(ua)) return "Samsung Internet";
  if (/Firefox\/|FxiOS\//.test(ua)) return "Firefox";
  if (/Chrome\/|CriOS\//.test(ua)) return "Chrome";
  if (/Version\//.test(ua) && /Safari\//.test(ua)) return "Safari";
  return null;
}

function systemName(ua: string): string | null {
  // iPhone and iPad first; Android before Linux, since Android user agents also say Linux.
  if (/iPhone/.test(ua)) return "iPhone";
  if (/iPad/.test(ua)) return "iPad";
  if (/Android/.test(ua)) return "Android";
  if (/Windows/.test(ua)) return "Windows";
  if (/Macintosh|Mac OS X/.test(ua)) return "macOS";
  if (/CrOS/.test(ua)) return "ChromeOS";
  if (/Linux/.test(ua)) return "Linux";
  return null;
}

export interface PurgeStore {
  deleteExpiredForUser(userId: string, expiredBefore: Date): Promise<number>;
  deleteExpiredOthers(userId: string, expiredBefore: Date, limit: number): Promise<number>;
}

export async function purgeExpiredSessions(
  store: PurgeStore,
  userId: string,
  now: Date = new Date(),
): Promise<{ own: number; others: number }> {
  const expiredBefore = new Date(now.getTime() - EXPIRED_SESSION_KEEP_MS);
  const own = await store.deleteExpiredForUser(userId, expiredBefore);
  const others = await store.deleteExpiredOthers(userId, expiredBefore, PURGE_OTHER_LIMIT);
  return { own, others };
}

export interface SqlPool {
  query(text: string, values: unknown[]): Promise<{ rowCount: number | null }>;
}

export function pgPurgeStore(pool: SqlPool): PurgeStore {
  return {
    async deleteExpiredForUser(userId, expiredBefore) {
      const result = await pool.query(
        'DELETE FROM "session" WHERE "userId" = $1 AND "expiresAt" < $2',
        [userId, expiredBefore],
      );
      return result.rowCount ?? 0;
    },
    async deleteExpiredOthers(userId, expiredBefore, limit) {
      const result = await pool.query(
        'DELETE FROM "session" WHERE "id" IN (SELECT "id" FROM "session" WHERE "userId" <> $1 AND "expiresAt" < $2 LIMIT $3)',
        [userId, expiredBefore, limit],
      );
      return result.rowCount ?? 0;
    },
  };
}

type AuthInstance = ReturnType<typeof createAuth>;

export function createSessionAccess(auth: AuthInstance, requestHeaders: Headers): SessionAccess {
  return {
    async current() {
      const result = await auth.api.getSession({ headers: requestHeaders });
      const session = result?.session;
      return session ? { id: session.id, token: session.token, userId: session.userId } : null;
    },
    async listForUser(userId) {
      // Better Auth's `listSessions` endpoint refuses sessions older than `freshAge` (one day), so
      // the list reads the same rows through the internal adapter.
      const context = await auth.$context;
      const rows = await context.internalAdapter.listSessions(userId);
      return rows.map((session) => ({
        id: session.id,
        token: session.token,
        userId: session.userId,
        createdAt: session.createdAt,
        updatedAt: session.updatedAt ?? null,
        expiresAt: session.expiresAt,
        ipAddress: session.ipAddress ?? null,
        userAgent: session.userAgent ?? null,
      }));
    },
    async revoke(token) {
      // Better Auth answers `status: true` even for a token it did not end, so check the answer.
      const result = await auth.api.revokeSession({ headers: requestHeaders, body: { token } });
      if (!result.status) throw new Error("session not ended");
    },
    async revokeAll() {
      const result = await auth.api.revokeSessions({ headers: requestHeaders });
      if (!result.status) throw new Error("sessions not ended");
    },
  };
}
