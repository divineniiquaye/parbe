/*
 * The visitor's browser identity (`api.md` §21.2, §23.2): the httpOnly `eb_chat` cookie and its
 * attributes. Pure helpers so the server action stays a thin wrapper and the negative cases run
 * under `node --test` with a mocked cookie store.
 */

export const CHAT_COOKIE = "eb_chat";

export const CHAT_COOKIE_MAX_AGE = 60 * 60 * 24 * 30;

const VISITOR_TOKEN = /^[A-Za-z0-9_-]{43}$/;

export function isVisitorToken(value: string | undefined): value is string {
  return typeof value === "string" && VISITOR_TOKEN.test(value);
}

export function ensureVisitorToken(current: string | undefined, generate: () => string): string {
  return isVisitorToken(current) ? current : generate();
}

export interface VisitorCookieOptions {
  httpOnly: true;
  secure: boolean;
  sameSite: "lax";
  path: "/";
  maxAge: number;
}

export function visitorCookieOptions(appEnv: string | undefined): VisitorCookieOptions {
  return {
    httpOnly: true,
    secure: appEnv !== "development",
    sameSite: "lax",
    path: "/",
    maxAge: CHAT_COOKIE_MAX_AGE,
  };
}

interface CookieDeleter {
  delete(options: { name: string; path: string }): unknown;
}

export function clearVisitorCookie(store: CookieDeleter): void {
  store.delete({ name: CHAT_COOKIE, path: "/" });
}
