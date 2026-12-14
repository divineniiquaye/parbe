import { proxyAuthRequest } from "@superhost/auth";

/*
 * Same-origin auth proxy (development-plan §13.3). The browser talks only to this origin; the
 * request goes server-to-server to the auth host, and status, body, location and every Set-Cookie
 * come back unchanged. No CORS is configured anywhere.
 */
export const dynamic = "force-dynamic";

export const GET = (request: Request) => proxyAuthRequest(request);
export const POST = (request: Request) => proxyAuthRequest(request);
