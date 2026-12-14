/*
 * Sign-in code for new devices (SEC-02; data-model.md §9.1, providers.md §3 and §5). A password
 * sign-in from a browser without a valid trust cookie stops before the session exists and asks for
 * a six-digit code, sent to the verified email or, when the email is not usable, to a verified Ghana
 * mobile. A correct code creates the session and sets a 30-day trust cookie for that browser.
 *
 * The rules here take a `DeviceTrustStore`, so they are tested without a database. `pgDeviceTrustStore`
 * is the production store (parameterised SQL on `user`, `signInChallenge` and `trustedDevice`), and
 * `deviceTrust()` is the Better Auth plugin that wires the rules to the sign-in and the endpoints. The
 * code is never stored (only an HMAC of it), never logged and never returned; the browser gets a
 * masked recipient, a channel and the time left.
 *
 * This is the custom plugin the card asks for. Better Auth's `twoFactor` plugin is not used.
 */

import { createHash, createHmac, randomBytes, randomInt, timingSafeEqual } from "node:crypto";

import type { BetterAuthPlugin } from "better-auth";
import {
  APIError,
  createAuthEndpoint,
  createAuthMiddleware,
  sessionMiddleware,
} from "better-auth/api";
import { deleteSessionCookie, setSessionCookie } from "better-auth/cookies";
import type { Pool } from "pg";

import { isPlaceholderEmail } from "./placeholder.ts";
import { parseUserAgent } from "./sessions.ts";

const SECOND = 1000;
const MINUTE = 60 * SECOND;
const DAY = 24 * 60 * MINUTE;

export const CODE_TTL_MS = 5 * MINUTE;
export const RESEND_WAIT_MS = 60 * SECOND;
export const MAX_WRONG_CODES = 3;
// A locked challenge refuses every try, right code included, for this long.
export const LOCK_MS = 10 * MINUTE;
export const TRUST_MS = 30 * DAY;

export const CHALLENGE_COOKIE = "device_challenge";
export const TRUST_COOKIE = "device_trust";

const GHANA_MOBILE = /^\+233[25]\d{8}$/;

export type DeviceChannel = "email" | "sms";

export interface ContactUser {
  id: string;
  email: string;
  emailVerified: boolean;
  phoneNumber: string | null;
  phoneNumberVerified: boolean;
  newDeviceCode: boolean;
}

export interface ChallengeRow {
  id: string;
  userId: string;
  codeHash: string;
  channel: DeviceChannel;
  attempts: number;
  lockedUntil: Date | null;
  expiresAt: Date;
  createdAt: Date;
}

export interface TrustRow {
  id: string;
  userId: string;
  tokenHash: string;
  label: string;
  createdAt: Date;
  lastUsedAt: Date | null;
  expiresAt: Date;
}

export interface DeviceTrustStore {
  findUser(userId: string): Promise<ContactUser | null>;
  setNewDeviceCode(userId: string, enabled: boolean): Promise<void>;
  findChallenge(id: string): Promise<ChallengeRow | null>;
  listChallenges(userId: string): Promise<ChallengeRow[]>;
  saveChallenge(row: ChallengeRow): Promise<void>;
  deleteChallenge(id: string): Promise<boolean>;
  findTrust(userId: string, tokenHash: string): Promise<TrustRow | null>;
  saveTrust(row: TrustRow): Promise<void>;
  touchTrust(id: string, at: Date): Promise<void>;
  deleteExpiredTrust(userId: string, now: Date): Promise<void>;
  deleteTrustForUser(userId: string): Promise<void>;
}

export type DeliverCode = (channel: DeviceChannel, to: string, code: string) => Promise<void>;

export interface ChallengeDeps {
  secret: string;
  deliver: DeliverCode;
  code?: () => string;
}

export const DELIVERY_FAILED_MESSAGE = "The code could not be sent. Try again in a moment.";

export class DeliveryFailed extends Error {
  constructor() {
    super(DELIVERY_FAILED_MESSAGE);
    this.name = "DeliveryFailed";
  }
}

export function ghanaMobile(phone: string | null | undefined): boolean {
  return typeof phone === "string" && GHANA_MOBILE.test(phone);
}

function emailUsable(user: ContactUser): boolean {
  return user.emailVerified && !isPlaceholderEmail(user.email);
}

function smsUsable(user: ContactUser): boolean {
  return user.phoneNumberVerified && ghanaMobile(user.phoneNumber);
}

export function chooseChannel(user: ContactUser): DeviceChannel | null {
  if (emailUsable(user)) return "email";
  if (smsUsable(user)) return "sms";
  return null;
}

function recipientFor(user: ContactUser, channel: DeviceChannel): string {
  if (channel === "email" && emailUsable(user)) return user.email;
  if (channel === "sms" && smsUsable(user) && user.phoneNumber) return user.phoneNumber;
  throw new Error("no deliverable recipient for this channel");
}

export function maskContact(channel: DeviceChannel, to: string): string {
  if (channel === "email") {
    const at = to.indexOf("@");
    return at > 0 ? `${to.charAt(0)}***${to.slice(at)}` : "***";
  }
  return `${to.slice(0, 6)}*****${to.slice(-2)}`;
}

export function generateCode(): string {
  return String(randomInt(0, 1_000_000)).padStart(6, "0");
}

export function hashCode(secret: string, challengeId: string, code: string): string {
  return createHmac("sha256", secret).update(`${challengeId}:${code}`).digest("base64url");
}

export function hashToken(token: string): string {
  return createHash("sha256").update(token).digest("base64url");
}

function newId(): string {
  return randomBytes(16).toString("base64url");
}

function newToken(): string {
  return randomBytes(32).toString("base64url");
}

function sameText(a: string, b: string): boolean {
  const left = Buffer.from(a);
  const right = Buffer.from(b);
  return left.length === right.length && timingSafeEqual(left, right);
}

export type SignInDecision =
  | { kind: "session" }
  | { kind: "code"; channel: DeviceChannel }
  | { kind: "refuse"; reason: "locked" | "channel" };

export async function decideSignIn(
  store: DeviceTrustStore,
  input: { user: ContactUser; trustToken: string | null; now: Date },
): Promise<SignInDecision> {
  const { user, trustToken, now } = input;
  if (!user.newDeviceCode) return { kind: "session" };

  if (trustToken) {
    const trust = await store.findTrust(user.id, hashToken(trustToken));
    if (trust && trust.expiresAt.getTime() > now.getTime()) {
      await store.touchTrust(trust.id, now);
      return { kind: "session" };
    }
  }

  const rows = await store.listChallenges(user.id);
  if (rows.some((row) => row.lockedUntil !== null && row.lockedUntil.getTime() > now.getTime())) {
    return { kind: "refuse", reason: "locked" };
  }

  const channel = chooseChannel(user);
  if (!channel) return { kind: "refuse", reason: "channel" };
  return { kind: "code", channel };
}

export interface ChallengeStarted {
  id: string;
  channel: DeviceChannel;
  maskedTo: string;
  expiresAt: Date;
}

// Starts the code step: replaces this user's older challenges that are not locked, sends the code,
// then stores the challenge.
// A delivery failure stores nothing, so no code can be entered that was never sent.
export async function startChallenge(
  store: DeviceTrustStore,
  deps: ChallengeDeps,
  input: { user: ContactUser; channel: DeviceChannel; now: Date },
): Promise<ChallengeStarted> {
  const { user, channel, now } = input;
  const to = recipientFor(user, channel);

  const stale = (await store.listChallenges(user.id)).filter(
    (row) => row.lockedUntil === null || row.lockedUntil.getTime() <= now.getTime(),
  );
  await Promise.all(stale.map((row) => store.deleteChallenge(row.id)));

  const id = newId();
  const code = (deps.code ?? generateCode)();
  try {
    await deps.deliver(channel, to, code);
  } catch {
    throw new DeliveryFailed();
  }

  const expiresAt = new Date(now.getTime() + CODE_TTL_MS);
  await store.saveChallenge({
    id,
    userId: user.id,
    codeHash: hashCode(deps.secret, id, code),
    channel,
    attempts: 0,
    lockedUntil: null,
    expiresAt,
    createdAt: now,
  });
  return { id, channel, maskedTo: maskContact(channel, to), expiresAt };
}

export type VerifyOutcome =
  | { kind: "ok"; userId: string; challengeId: string }
  | { kind: "wrong"; attemptsLeft: number }
  | { kind: "locked"; lockedUntil: Date }
  | { kind: "expired" }
  | { kind: "missing" };

export async function verifyChallenge(
  store: DeviceTrustStore,
  secret: string,
  input: { challengeId: string; code: string; now: Date },
): Promise<VerifyOutcome> {
  const { challengeId, code, now } = input;
  const row = await store.findChallenge(challengeId);
  if (!row) return { kind: "missing" };
  if (row.lockedUntil !== null && row.lockedUntil.getTime() > now.getTime()) {
    return { kind: "locked", lockedUntil: row.lockedUntil };
  }
  if (row.expiresAt.getTime() <= now.getTime()) return { kind: "expired" };

  if (sameText(hashCode(secret, row.id, code), row.codeHash)) {
    const removed = await store.deleteChallenge(row.id);
    return removed ? { kind: "ok", userId: row.userId, challengeId: row.id } : { kind: "missing" };
  }

  const attempts = row.attempts + 1;
  if (attempts >= MAX_WRONG_CODES) {
    const lockedUntil = new Date(now.getTime() + LOCK_MS);
    const expiresAt = row.expiresAt.getTime() > lockedUntil.getTime() ? row.expiresAt : lockedUntil;
    await store.saveChallenge({ ...row, attempts, lockedUntil, expiresAt });
    return { kind: "locked", lockedUntil };
  }
  await store.saveChallenge({ ...row, attempts });
  return { kind: "wrong", attemptsLeft: MAX_WRONG_CODES - attempts };
}

export type ResendOutcome =
  | { kind: "sent"; channel: DeviceChannel; maskedTo: string; expiresAt: Date }
  | { kind: "wait"; seconds: number }
  | { kind: "locked" }
  | { kind: "channel" }
  | { kind: "missing" };

export async function resendChallenge(
  store: DeviceTrustStore,
  deps: ChallengeDeps,
  input: { challengeId: string; now: Date },
): Promise<ResendOutcome> {
  const { challengeId, now } = input;
  const row = await store.findChallenge(challengeId);
  if (!row) return { kind: "missing" };
  if (row.lockedUntil !== null && row.lockedUntil.getTime() > now.getTime())
    return { kind: "locked" };

  const waited = now.getTime() - row.createdAt.getTime();
  if (waited < RESEND_WAIT_MS) {
    return { kind: "wait", seconds: Math.ceil((RESEND_WAIT_MS - waited) / SECOND) };
  }

  const user = await store.findUser(row.userId);
  if (!user) return { kind: "missing" };
  const channel = chooseChannel(user);
  if (!channel) return { kind: "channel" };
  const to = recipientFor(user, channel);

  const code = (deps.code ?? generateCode)();
  try {
    await deps.deliver(channel, to, code);
  } catch {
    throw new DeliveryFailed();
  }

  const expiresAt = new Date(now.getTime() + CODE_TTL_MS);
  await store.saveChallenge({
    ...row,
    channel,
    codeHash: hashCode(deps.secret, row.id, code),
    attempts: 0,
    expiresAt,
    createdAt: now,
  });
  return { kind: "sent", channel, maskedTo: maskContact(channel, to), expiresAt };
}

export async function issueTrust(
  store: DeviceTrustStore,
  input: { userId: string; label: string; now: Date },
): Promise<{ token: string; expiresAt: Date }> {
  const { userId, label, now } = input;
  await store.deleteExpiredTrust(userId, now);
  const token = newToken();
  const expiresAt = new Date(now.getTime() + TRUST_MS);
  await store.saveTrust({
    id: newId(),
    userId,
    tokenHash: hashToken(token),
    label,
    createdAt: now,
    lastUsedAt: null,
    expiresAt,
  });
  return { token, expiresAt };
}

export async function forgetTrustedDevices(store: DeviceTrustStore, userId: string): Promise<void> {
  await store.deleteTrustForUser(userId);
}

interface UserRow {
  id: string;
  email: string;
  emailVerified: boolean;
  phoneNumber: string | null;
  phoneNumberVerified: boolean;
  newDeviceCode: boolean;
}

interface ChallengeSqlRow {
  id: string;
  userId: string;
  codeHash: string;
  channel: DeviceChannel;
  attempts: number;
  lockedUntil: Date | null;
  expiresAt: Date;
  createdAt: Date;
}

interface TrustSqlRow {
  id: string;
  userId: string;
  tokenHash: string;
  label: string;
  createdAt: Date;
  lastUsedAt: Date | null;
  expiresAt: Date;
}

function challengeFrom(row: ChallengeSqlRow): ChallengeRow {
  return {
    id: row.id,
    userId: row.userId,
    codeHash: row.codeHash,
    channel: row.channel,
    attempts: Number(row.attempts),
    lockedUntil: row.lockedUntil,
    expiresAt: row.expiresAt,
    createdAt: row.createdAt,
  };
}

function trustFrom(row: TrustSqlRow): TrustRow {
  return {
    id: row.id,
    userId: row.userId,
    tokenHash: row.tokenHash,
    label: row.label,
    createdAt: row.createdAt,
    lastUsedAt: row.lastUsedAt,
    expiresAt: row.expiresAt,
  };
}

export function pgDeviceTrustStore(pool: Pool): DeviceTrustStore {
  return {
    async findUser(userId) {
      const result = await pool.query<UserRow>(
        'SELECT "id", "email", "emailVerified", "phoneNumber", "phoneNumberVerified", "newDeviceCode" FROM "user" WHERE "id" = $1',
        [userId],
      );
      return result.rows[0] ?? null;
    },
    async setNewDeviceCode(userId, enabled) {
      await pool.query('UPDATE "user" SET "newDeviceCode" = $2 WHERE "id" = $1', [userId, enabled]);
    },
    async findChallenge(id) {
      const result = await pool.query<ChallengeSqlRow>(
        'SELECT "id", "userId", "codeHash", "channel", "attempts", "lockedUntil", "expiresAt", "createdAt" FROM "signInChallenge" WHERE "id" = $1',
        [id],
      );
      const row = result.rows[0];
      return row ? challengeFrom(row) : null;
    },
    async listChallenges(userId) {
      const result = await pool.query<ChallengeSqlRow>(
        'SELECT "id", "userId", "codeHash", "channel", "attempts", "lockedUntil", "expiresAt", "createdAt" FROM "signInChallenge" WHERE "userId" = $1',
        [userId],
      );
      return result.rows.map(challengeFrom);
    },
    async saveChallenge(row) {
      await pool.query(
        `INSERT INTO "signInChallenge" ("id", "userId", "codeHash", "channel", "attempts", "lockedUntil", "expiresAt", "createdAt")
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT ("id") DO UPDATE SET
           "codeHash" = EXCLUDED."codeHash",
           "channel" = EXCLUDED."channel",
           "attempts" = EXCLUDED."attempts",
           "lockedUntil" = EXCLUDED."lockedUntil",
           "expiresAt" = EXCLUDED."expiresAt",
           "createdAt" = EXCLUDED."createdAt"`,
        [
          row.id,
          row.userId,
          row.codeHash,
          row.channel,
          row.attempts,
          row.lockedUntil,
          row.expiresAt,
          row.createdAt,
        ],
      );
    },
    async deleteChallenge(id) {
      const result = await pool.query('DELETE FROM "signInChallenge" WHERE "id" = $1', [id]);
      return (result.rowCount ?? 0) > 0;
    },
    async findTrust(userId, tokenHash) {
      const result = await pool.query<TrustSqlRow>(
        'SELECT "id", "userId", "tokenHash", "label", "createdAt", "lastUsedAt", "expiresAt" FROM "trustedDevice" WHERE "userId" = $1 AND "tokenHash" = $2',
        [userId, tokenHash],
      );
      const row = result.rows[0];
      return row ? trustFrom(row) : null;
    },
    async saveTrust(row) {
      await pool.query(
        'INSERT INTO "trustedDevice" ("id", "userId", "tokenHash", "label", "createdAt", "lastUsedAt", "expiresAt") VALUES ($1, $2, $3, $4, $5, $6, $7)',
        [
          row.id,
          row.userId,
          row.tokenHash,
          row.label,
          row.createdAt,
          row.lastUsedAt,
          row.expiresAt,
        ],
      );
    },
    async touchTrust(id, at) {
      await pool.query('UPDATE "trustedDevice" SET "lastUsedAt" = $2 WHERE "id" = $1', [id, at]);
    },
    async deleteExpiredTrust(userId, now) {
      await pool.query('DELETE FROM "trustedDevice" WHERE "userId" = $1 AND "expiresAt" <= $2', [
        userId,
        now,
      ]);
    },
    async deleteTrustForUser(userId) {
      await pool.query('DELETE FROM "trustedDevice" WHERE "userId" = $1', [userId]);
    },
  };
}

export type PasswordStep =
  | { kind: "keep" }
  | { kind: "refuse"; error: APIError }
  | { kind: "challenge"; started: ChallengeStarted };

export async function afterPasswordStep(
  store: DeviceTrustStore,
  deps: ChallengeDeps,
  input: { userId: string; trustToken: string | null; now: Date },
): Promise<PasswordStep> {
  const user = await store.findUser(input.userId);
  // A session without its user should not happen. It is refused, never let through.
  if (!user) return { kind: "refuse", error: codeError("unavailable") };

  const decision = await decideSignIn(store, {
    user,
    trustToken: input.trustToken,
    now: input.now,
  });
  if (decision.kind === "session") return { kind: "keep" };
  if (decision.kind === "refuse") {
    return {
      kind: "refuse",
      error: codeError(decision.reason === "locked" ? "locked" : "channel"),
    };
  }
  // Without the secret no challenge can be signed or checked: fail closed.
  if (!deps.secret) return { kind: "refuse", error: codeError("notSent") };

  try {
    const started = await startChallenge(store, deps, {
      user,
      channel: decision.channel,
      now: input.now,
    });
    return { kind: "challenge", started };
  } catch (error) {
    if (error instanceof DeliveryFailed) return { kind: "refuse", error: codeError("notSent") };
    throw error;
  }
}

export async function settlePasswordSignIn(
  work: () => Promise<PasswordStep>,
  endSession: () => Promise<void>,
): Promise<PasswordStep> {
  let step: PasswordStep;
  try {
    step = await work();
  } catch {
    step = { kind: "refuse", error: codeError("unavailable") };
  }
  if (step.kind !== "keep") {
    await endSession().catch(() => undefined);
  }
  return step;
}

type SessionCookieContext = Parameters<typeof deleteSessionCookie>[0];

async function endSessionAfterPassword(ctx: SessionCookieContext, token: string): Promise<void> {
  try {
    await ctx.context.internalAdapter.deleteSession(token);
  } finally {
    deleteSessionCookie(ctx, true);
    ctx.context.setNewSession(null);
  }
}

export interface DeviceTrustOptions {
  secret: string;
  pool: Pool;
  deliver: DeliverCode;
  code?: () => string;
}

const CODE_ERRORS = {
  expired: {
    status: "BAD_REQUEST",
    code: "CODE_EXPIRED",
    message: "That code has expired. Ask for a new one.",
  },
  locked: {
    status: "TOO_MANY_REQUESTS",
    code: "CODE_LOCKED",
    message: "Too many wrong codes. Wait 10 minutes, then sign in again.",
  },
  missing: {
    status: "BAD_REQUEST",
    code: "CODE_NOT_FOUND",
    message: "Sign in again to get a new code.",
  },
  channel: {
    status: "FORBIDDEN",
    code: "CODE_CHANNEL_UNAVAILABLE",
    message:
      "We cannot send a code to this account. Sign in with an email code or a phone code instead.",
  },
  notSent: {
    status: "SERVICE_UNAVAILABLE",
    code: "CODE_NOT_SENT",
    message: DELIVERY_FAILED_MESSAGE,
  },
  // Any failure after a password sign-in created a session. The text is deliberately generic: a
  // database error message can name tables or carry parameters.
  unavailable: {
    status: "SERVICE_UNAVAILABLE",
    code: "CODE_UNAVAILABLE",
    message: "Sign-in is not available right now. Try again in a moment.",
  },
} as const;

function codeError(kind: keyof typeof CODE_ERRORS) {
  const entry = CODE_ERRORS[kind];
  return new APIError(entry.status, { code: entry.code, message: entry.message });
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function standardBody<T>(accept: (value: unknown) => value is T, message: string) {
  return {
    "~standard": {
      version: 1 as const,
      vendor: "superhost",
      validate(value: unknown) {
        return accept(value) ? { value } : { issues: [{ message }] };
      },
      types: undefined as unknown as { input: T; output: T },
    },
  };
}

const settingBody = standardBody(
  (value): value is { enabled: boolean } => isRecord(value) && typeof value.enabled === "boolean",
  "Choose on or off.",
);

const codeBody = standardBody(
  (value): value is { code: string } =>
    isRecord(value) && typeof value.code === "string" && /^\d{6}$/.test(value.code),
  "Enter all six digits.",
);

function userAgentOf(request: Request | undefined): string | null {
  return request?.headers.get("user-agent") ?? null;
}

export function deviceTrust(options: DeviceTrustOptions) {
  const store = pgDeviceTrustStore(options.pool);
  const deps: ChallengeDeps = {
    secret: options.secret,
    deliver: options.deliver,
    code: options.code,
  };

  return {
    id: "device-trust",
    schema: {
      user: {
        fields: {
          newDeviceCode: { type: "boolean", required: true, defaultValue: false, input: false },
        },
      },
      trustedDevice: {
        fields: {
          userId: {
            type: "string",
            required: true,
            references: { model: "user", field: "id", onDelete: "cascade" },
          },
          tokenHash: { type: "string", required: true, unique: true },
          label: { type: "string", required: true },
          createdAt: { type: "date", required: true },
          lastUsedAt: { type: "date", required: false },
          expiresAt: { type: "date", required: true },
        },
      },
      signInChallenge: {
        fields: {
          userId: {
            type: "string",
            required: true,
            references: { model: "user", field: "id", onDelete: "cascade" },
          },
          codeHash: { type: "string", required: true },
          channel: { type: "string", required: true },
          attempts: { type: "number", required: true, defaultValue: 0 },
          lockedUntil: { type: "date", required: false },
          expiresAt: { type: "date", required: true },
          createdAt: { type: "date", required: true },
        },
      },
    },
    endpoints: {
      setNewDeviceCode: createAuthEndpoint(
        "/device-code/settings",
        { method: "POST", body: settingBody, use: [sessionMiddleware] },
        async (ctx) => {
          // Turning the switch off signs no one out: it only changes the next password sign-in.
          await store.setNewDeviceCode(ctx.context.session.user.id, ctx.body.enabled);
          return ctx.json({ enabled: ctx.body.enabled });
        },
      ),

      verifyDeviceCode: createAuthEndpoint(
        "/device-code/verify",
        { method: "POST", body: codeBody },
        async (ctx) => {
          const code = ctx.body.code;

          const cookie = ctx.context.createAuthCookie(CHALLENGE_COOKIE);
          const challengeId = (await ctx.getSignedCookie(cookie.name, options.secret)) || null;
          const outcome = await verifyChallenge(store, options.secret, {
            challengeId: challengeId ?? "",
            code,
            now: new Date(),
          });

          if (outcome.kind === "wrong") {
            const left = outcome.attemptsLeft;
            throw new APIError("BAD_REQUEST", {
              code: "CODE_INVALID",
              message: `That code is wrong. ${left} ${left === 1 ? "try" : "tries"} left.`,
            });
          }
          if (outcome.kind === "locked") {
            // A locked challenge is finished: its cookie goes too, so the browser holds nothing to retry.
            ctx.setCookie(cookie.name, "", { ...cookie.attributes, maxAge: 0 });
            throw codeError("locked");
          }
          if (outcome.kind === "expired") throw codeError("expired");
          if (outcome.kind === "missing") throw codeError("missing");

          const user = await ctx.context.internalAdapter.findUserById(outcome.userId);
          if (!user) throw codeError("missing");
          const session = await ctx.context.internalAdapter.createSession(user.id, false);
          if (!session) throw codeError("missing");
          await setSessionCookie(ctx, { session, user }, false);

          const now = new Date();
          const trust = await issueTrust(store, {
            userId: user.id,
            label: parseUserAgent(userAgentOf(ctx.request)),
            now,
          });
          const trustCookie = ctx.context.createAuthCookie(TRUST_COOKIE, {
            maxAge: TRUST_MS / SECOND,
          });
          ctx.setCookie(trustCookie.name, trust.token, trustCookie.attributes);
          ctx.setCookie(cookie.name, "", { ...cookie.attributes, maxAge: 0 });

          return ctx.json({ ok: true });
        },
      ),

      resendDeviceCode: createAuthEndpoint(
        "/device-code/resend",
        { method: "POST" },
        async (ctx) => {
          const cookie = ctx.context.createAuthCookie(CHALLENGE_COOKIE);
          const challengeId = (await ctx.getSignedCookie(cookie.name, options.secret)) || "";
          try {
            const outcome = await resendChallenge(store, deps, { challengeId, now: new Date() });
            if (outcome.kind === "missing") throw codeError("missing");
            if (outcome.kind === "locked") throw codeError("locked");
            if (outcome.kind === "channel") throw codeError("channel");
            if (outcome.kind === "wait") {
              throw new APIError("TOO_MANY_REQUESTS", {
                code: "CODE_RESEND_WAIT",
                message: `Wait ${outcome.seconds} seconds before asking for another code.`,
              });
            }
            return ctx.json({
              channel: outcome.channel,
              maskedTo: outcome.maskedTo,
              expiresInSeconds: CODE_TTL_MS / SECOND,
            });
          } catch (error) {
            if (error instanceof DeliveryFailed) throw codeError("notSent");
            throw error;
          }
        },
      ),
    },

    hooks: {
      after: [
        {
          matcher: (context) => context.path === "/sign-in/email",
          handler: createAuthMiddleware(async (ctx) => {
            const newSession = ctx.context.newSession;
            if (!newSession) return;
            const trustCookie = ctx.context.createAuthCookie(TRUST_COOKIE);
            const trustToken = ctx.getCookie(trustCookie.name) ?? null;

            // The password created a session. Whatever happens next, a refusal removes it first.
            const step = await settlePasswordSignIn(
              () =>
                afterPasswordStep(store, deps, {
                  userId: newSession.user.id,
                  trustToken,
                  now: new Date(),
                }),
              () => endSessionAfterPassword(ctx, newSession.session.token),
            );
            if (step.kind === "keep") return;
            if (step.kind === "refuse") throw step.error;

            const challenge = ctx.context.createAuthCookie(CHALLENGE_COOKIE, { maxAge: 15 * 60 });
            try {
              await ctx.setSignedCookie(
                challenge.name,
                step.started.id,
                options.secret,
                challenge.attributes,
              );
            } catch {
              // The session is already gone; without the cookie the code cannot be entered.
              throw codeError("unavailable");
            }
            return ctx.json({
              codeRequired: true,
              channel: step.started.channel,
              maskedTo: step.started.maskedTo,
              expiresInSeconds: CODE_TTL_MS / SECOND,
            });
          }),
        },
        {
          matcher: (context) => context.path === "/revoke-sessions",
          handler: createAuthMiddleware(async (ctx) => {
            const userId = ctx.context.session?.user.id;
            if (userId) await forgetTrustedDevices(store, userId);
          }),
        },
      ],
    },
  } satisfies BetterAuthPlugin;
}
