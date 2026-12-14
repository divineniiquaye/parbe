import { getSessionCookie } from "better-auth/cookies";
import { type NextRequest, NextResponse } from "next/server";

import { sessionCookieConfig } from "@parbe/auth/cookies";

/*
 * Fast cookie gate for the account pages. It reads the cookie name only; the real check is
 * `auth.api.getSession` on the page. With no session cookie the visitor goes to sign-in, and comes
 * back to the page that was asked for.
 */
export function proxy(request: NextRequest) {
  if (getSessionCookie(request, sessionCookieConfig)) return NextResponse.next();

  const url = request.nextUrl.clone();
  const next = `${request.nextUrl.pathname}${request.nextUrl.search}`;
  url.pathname = "/sign-in";
  url.search = `?next=${encodeURIComponent(next)}`;
  return NextResponse.redirect(url);
}

export const config = {
  matcher: ["/account/:path*"],
};
