// The same-origin auth proxy the website uses (development-plan §13.3). The browser only talks to
// `https://ebaarhomes.com/api/auth/*`; this forwards server-to-server to the auth host, so no CORS is
// configured anywhere and the session cookie is set for `.ebaarhomes.com` by the auth host.
//
// The admin handler strips `x-ebaar-client-ip` unless it carries the matching proxy token, so
// per-IP rate limits see the guest's IP rather than the website server's.

import { createHash, timingSafeEqual } from "node:crypto";

import type { AuthEnv } from "./env.ts";

const FORWARDED_HEADERS = ["cookie", "content-type", "accept", "user-agent", "origin"] as const;
const RETURNED_HEADERS = ["content-type", "location"] as const;

type FetchLike = (input: string | URL | Request, init?: RequestInit) => Promise<Response>;

export function tokensMatch(supplied: string | null, expected: string | undefined): boolean {
  if (!supplied || !expected) return false;
  const left = createHash("sha256").update(supplied).digest();
  const right = createHash("sha256").update(expected).digest();
  return timingSafeEqual(left, right);
}

export function forwardAuthRequest(request: Request, env: AuthEnv = process.env): Request {
  const headers = new Headers(request.headers);
  const trusted = tokensMatch(headers.get("x-ebaar-proxy-token"), env.AUTH_PROXY_TOKEN);
  headers.delete("x-ebaar-proxy-token");
  if (!trusted) headers.delete("x-ebaar-client-ip");

  const init: RequestInit & { duplex?: "half" } = {
    method: request.method,
    headers,
  };
  if (request.body) {
    init.body = request.body;
    init.duplex = "half";
  }
  return new Request(request.url, init);
}

export async function proxyAuthRequest(
  request: Request,
  env: AuthEnv = process.env,
  fetchImpl: FetchLike = fetch,
): Promise<Response> {
  const base = env.BETTER_AUTH_URL?.trim().replace(/\/+$/, "");
  if (!base) throw new Error("BETTER_AUTH_URL is not set; the auth proxy cannot forward.");

  const incoming = new URL(request.url);
  const upstreamUrl = `${base}${incoming.pathname}${incoming.search}`;

  const headers = new Headers();
  for (const name of FORWARDED_HEADERS) {
    const value = request.headers.get(name);
    if (value !== null) headers.set(name, value);
  }
  // Never trust a client-sent proxy token or client-ip header here: both are set below.
  const clientIp = firstForwardedFor(request.headers) ?? request.headers.get("x-real-ip");
  if (clientIp) headers.set("x-ebaar-client-ip", clientIp);
  if (env.AUTH_PROXY_TOKEN) headers.set("x-ebaar-proxy-token", env.AUTH_PROXY_TOKEN);

  const init: RequestInit = {
    method: request.method,
    headers,
    redirect: "manual",
    cache: "no-store",
  };
  if (request.method !== "GET" && request.method !== "HEAD") {
    init.body = await request.arrayBuffer();
  }

  const upstream = await fetchImpl(upstreamUrl, init);

  const responseHeaders = new Headers();
  for (const name of RETURNED_HEADERS) {
    const value = upstream.headers.get(name);
    if (value !== null) responseHeaders.set(name, value);
  }
  for (const cookie of upstream.headers.getSetCookie()) {
    responseHeaders.append("set-cookie", cookie);
  }

  const body =
    upstream.status === 204 || upstream.status === 304 ? null : await upstream.arrayBuffer();
  return new Response(body, { status: upstream.status, headers: responseHeaders });
}

function firstForwardedFor(headers: Headers): string | null {
  const forwarded = headers.get("x-forwarded-for");
  if (!forwarded) return null;
  const first = forwarded.split(",")[0]?.trim();
  return first ? first : null;
}
