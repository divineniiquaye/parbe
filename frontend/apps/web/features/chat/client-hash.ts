import { createHmac } from "node:crypto";

/*
 * The website's `X-Chat-Client` header (api.md §21.2): a salted hash of the client address with
 * the server-only `WEB_SERVICE_TOKEN` as the key. The raw address never leaves this module, is
 * never sent to the API and is never logged. Node's built-in crypto only; no package.
 */

export const UNKNOWN_CLIENT = "unknown";

interface HeaderReader {
  get(name: string): string | null;
}

export function clientIpFromHeaders(headers: HeaderReader): string {
  const forwarded = headers.get("x-forwarded-for");
  if (forwarded) {
    const first = forwarded.split(",")[0]?.trim();
    if (first) return first;
  }
  const real = headers.get("x-real-ip")?.trim();
  if (real) return real;
  return UNKNOWN_CLIENT;
}

export function utcDate(now: Date): string {
  return now.toISOString().slice(0, 10);
}

export function chatClientHash(secret: string, date: string, ip: string): string {
  return createHmac("sha256", secret)
    .update(`chat-client|${date}|${ip}`)
    .digest("hex")
    .slice(0, 32);
}
