import { getSessionCookie } from "better-auth/cookies";
import { type NextRequest, NextResponse } from "next/server";

import { legacyCookieCleanup } from "@superhost/auth/cookies";

const UNGATED = ["/sign-in", "/sign-up", "/verify", "/api/"];

export function proxy(request: NextRequest) {
  // A legacy host-only cookie beside the domain cookie: drop it, then repeat the same request
  // (307 keeps the method and body).
  const cleanup = legacyCookieCleanup(request.headers.get("cookie"), process.env);
  if (cleanup) {
    const response = NextResponse.redirect(request.nextUrl.clone(), 307);
    for (const cookie of cleanup) response.headers.append("set-cookie", cookie);
    return response;
  }

  /*
   * Fast path only: a missing session cookie sends the visitor to sign-in. The real check is
   * getSession() in the (app) layout, so a stale cookie still cannot read data.
   */
  const { pathname } = request.nextUrl;
  if (UNGATED.some((path) => pathname.startsWith(path))) return NextResponse.next();
  if (getSessionCookie(request)) return NextResponse.next();
  const url = request.nextUrl.clone();
  const next = `${pathname}${request.nextUrl.search}`;
  url.pathname = "/sign-in";
  url.search = `?next=${encodeURIComponent(next)}`;
  return NextResponse.redirect(url);
}

export const config = {
  matcher: [
    "/sign-in",
    "/sign-up",
    "/verify",
    "/api/uploads",
    "/no-access",
    "/dashboard/:path*",
    "/properties/:path*",
    "/listings/:path*",
    "/calendar/:path*",
    "/reservations/:path*",
    "/cleaning/:path*",
    "/maintenance/:path*",
    "/team/:path*",
    "/audit/:path*",
    "/settings/:path*",
    "/onboarding/:path*",
  ],
};
