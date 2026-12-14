/*
 * The `/reviews/<token>` carve-out (AGENTS.md §7, design-tokens.md §8.7): the emailed review link is
 * the one place a token may appear in a URL, so the response must not leak it through `Referer`.
 * `proxy.ts` applies these rules and keeps the route off the sign-in gate; this plain module is the
 * node-testable half.
 */

export const REVIEW_MATCHER = "/reviews/:path*";

export const REVIEW_REFERRER_POLICY = "no-referrer";

export function isReviewPath(pathname: string): boolean {
  return pathname === "/reviews" || pathname.startsWith("/reviews/");
}

export type ProxyDecision = { type: "pass"; headers: Record<string, string> } | { type: "sign-in" };

export function proxyDecision(pathname: string, signedIn: boolean): ProxyDecision {
  if (isReviewPath(pathname)) {
    return { type: "pass", headers: { "Referrer-Policy": REVIEW_REFERRER_POLICY } };
  }
  return signedIn ? { type: "pass", headers: {} } : { type: "sign-in" };
}
