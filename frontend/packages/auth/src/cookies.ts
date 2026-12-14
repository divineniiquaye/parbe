/*
 * Session cookie names, shared by the apps and the web proxy (development-plan §13.3).
 * The prefix and name are Better Auth defaults; `getSessionCookie` also looks for the
 * `__Secure-` form, so one config serves both local and production cookies.
 */

import type { AuthEnv } from "./env.ts";

export const sessionCookieConfig = {
  cookiePrefix: "better-auth",
  cookieName: "session_token",
} as const;

export function sessionCookieName(env: AuthEnv): string {
  return env.APP_ENV === "development"
    ? "better-auth.session_token"
    : "__Secure-better-auth.session_token";
}

/*
 * Legacy host-only cookies. Before `AUTH_COOKIE_DOMAIN` was set, the auth host issued host-only
 * cookies; now it issues the same names with `Domain=…`. A browser keeps both and sends both under
 * one name, and the server can read the stale one for ever. A `Set-Cookie` without `Domain` only
 * matches the host-only cookie, so expiring that variant leaves the domain cookie alone.
 */

const AUTH_COOKIE_NAME = new RegExp(
  `^(?:__Secure-)?${sessionCookieConfig.cookiePrefix}\\.` +
    `(?:${sessionCookieConfig.cookieName}|dont_remember|(?:session_data|account_data)(?:\\.\\d+)?)$`,
);

const CLEANUP_MARKER = "ebaar.legacy_cookie_cleanup";
const CLEANUP_MARKER_SECONDS = 60;

export function legacyCookieCleanup(cookieHeader: string | null, env: AuthEnv): string[] | null {
  if (!env.AUTH_COOKIE_DOMAIN?.trim() || !cookieHeader) return null;

  const counts = new Map<string, number>();
  for (const pair of cookieHeader.split(";")) {
    const separator = pair.indexOf("=");
    if (separator === -1) continue;
    const name = pair.slice(0, separator).trim();
    counts.set(name, (counts.get(name) ?? 0) + 1);
  }
  if (counts.has(CLEANUP_MARKER) || counts.has(`__Secure-${CLEANUP_MARKER}`)) return null;

  const duplicated = [...counts]
    .filter(([name, count]) => count > 1 && AUTH_COOKIE_NAME.test(name))
    .map(([name]) => name);
  if (duplicated.length === 0) return null;

  const secure = duplicated.some((name) => name.startsWith("__Secure-"));
  const marker = secure ? `__Secure-${CLEANUP_MARKER}` : CLEANUP_MARKER;
  return [
    ...duplicated.map((name) => hostOnlyCookie(name, "", 0)),
    hostOnlyCookie(marker, "1", CLEANUP_MARKER_SECONDS),
  ];
}

function hostOnlyCookie(name: string, value: string, maxAge: number): string {
  const secure = name.startsWith("__Secure-") ? "; Secure" : "";
  return `${name}=${value}; Max-Age=${maxAge}; Path=/${secure}; HttpOnly; SameSite=Lax`;
}
