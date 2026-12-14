/*
 * `?next=` returns a guest to the page that asked for a sign-in (/homes/x/book in EB-13, /account).
 * Only a path on this site is accepted: anything absolute, protocol-relative, backslash or control
 * character is not a destination, so the parameter can never become an open redirect.
 *
 * With no usable `next`, a signed-in person goes home by role (UX-04): a guest to their bookings,
 * staff to the account page, which keeps the staff portal link. The role is read on the server from
 * `GET /v1/me` (`isStaff`); the browser never picks it.
 */

export const AFTER_SIGN_IN = "/account";

export const GUEST_HOME = "/bookings";

export const SIGN_IN_ROUTE = "/sign-in";

export function requestedPath(raw: string | string[] | undefined | null): string | null {
  const value = (Array.isArray(raw) ? raw[0] : raw)?.trim();
  if (!value || value.length > 512) return null;
  if (!value.startsWith("/")) return null;
  // `//host` and `/\host` are protocol-relative in browsers.
  if (value.startsWith("//") || value.includes("\\")) return null;
  for (const character of value) {
    const code = character.codePointAt(0) ?? 0;
    if (code < 0x20 || code === 0x7f) return null;
  }
  const pathname = value.split("?")[0] ?? value;
  if (pathname === SIGN_IN_ROUTE || pathname === `${SIGN_IN_ROUTE}/`) return null;
  return value;
}

export function safeNextPath(raw: string | string[] | undefined | null): string {
  return requestedPath(raw) ?? AFTER_SIGN_IN;
}

export function homeFor(isStaff: boolean): string {
  return isStaff ? AFTER_SIGN_IN : GUEST_HOME;
}

export function signedInPath(raw: string | string[] | undefined | null, isStaff: boolean): string {
  return requestedPath(raw) ?? homeFor(isStaff);
}
