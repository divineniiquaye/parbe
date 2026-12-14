import { getSessionCookie } from "better-auth/cookies";
import { type NextRequest, NextResponse } from "next/server";

import { sessionCookieConfig } from "@superhost/auth/cookies";

import { proxyDecision } from "./features/reviews/proxy-rules";

/*
 * Fast cookie gate for the pages added by EB-13/EB-17 (development-plan §13.3) and the review link
 * (GE-15). It reads the cookie name only; the real check is `auth.api.getSession` on the page. No
 * session → sign in, then come back to the page that was asked for. `/reviews/*` is the one
 * exception: the emailed link needs no session and must send no referrer (AGENTS.md §7).
 */
export function proxy(request: NextRequest) {
  const decision = proxyDecision(
    request.nextUrl.pathname,
    Boolean(getSessionCookie(request, sessionCookieConfig)),
  );

  if (decision.type === "pass") {
    return NextResponse.next({ headers: decision.headers });
  }

  const url = request.nextUrl.clone();
  const next = `${request.nextUrl.pathname}${request.nextUrl.search}`;
  url.pathname = "/sign-in";
  url.search = `?next=${encodeURIComponent(next)}`;
  return NextResponse.redirect(url);
}

export const config = {
  matcher: ["/reviews/:path*", "/bookings/:path*", "/account/:path*", "/homes/:slug/book"],
};
