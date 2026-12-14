import { isBotUserAgent } from "./bot.ts";
import { VISIT_BODY_LIMIT_BYTES, VISIT_REFERRER_MAX, VISIT_USER_AGENT_MAX } from "./limits.ts";
import { normaliseVisitPath } from "./path.ts";

/*
 * The server half of the visit beacon (`api.md` §27, `data-model.md` §10.9): `POST /api/visit` on
 * our own origin. Every path through this module ends in `204`, stored or dropped, so the browser
 * learns nothing; the raw body, IP and user agent are never logged or written anywhere. The route
 * only composes the API's body and hands it to `forward`; a failure or the 2 s timeout is ignored.
 */

export interface PageViewEvent {
  path: string;
  referrer: string;
  ip: string;
  userAgent: string;
  country: string;
  gpc: boolean;
}

export interface VisitDependencies {
  forward: (event: PageViewEvent) => Promise<unknown>;
}

interface VisitBody {
  path: string;
  referrer: string;
}

const NO_CONTENT = 204;

function noContent(): Response {
  return new Response(null, { status: NO_CONTENT });
}

function isBeaconContentType(value: string | null): boolean {
  if (value === null || value.trim() === "") return true;
  const type = value.split(";", 1)[0]?.trim().toLowerCase() ?? "";
  return type === "application/json" || type === "text/plain";
}

async function readLimitedBody(request: Request, limit: number): Promise<string | null> {
  const declared = Number(request.headers.get("content-length"));
  if (Number.isFinite(declared) && declared > limit) return null;

  const stream = request.body;
  if (stream === null) return "";

  const reader = stream.getReader();
  const decoder = new TextDecoder();
  let size = 0;
  let text = "";
  for (;;) {
    // Sequential by nature: the cap is only known after each chunk has been read.
    // oxlint-disable-next-line no-await-in-loop
    const { done, value } = await reader.read();
    if (done) break;
    size += value.byteLength;
    if (size > limit) {
      // oxlint-disable-next-line no-await-in-loop -- cancelling the rest of an over-size body.
      await reader.cancel().catch(() => undefined);
      return null;
    }
    text += decoder.decode(value, { stream: true });
  }
  return text + decoder.decode();
}

function parseBody(raw: string): VisitBody | null {
  let value: unknown;
  try {
    value = JSON.parse(raw);
  } catch {
    return null;
  }
  if (value === null || typeof value !== "object" || Array.isArray(value)) return null;

  const record = value as Record<string, unknown>;
  for (const key of Object.keys(record)) {
    if (key !== "path" && key !== "referrer") return null;
  }
  if (typeof record.path !== "string" || record.path.trim() === "") return null;
  if (record.referrer !== undefined && typeof record.referrer !== "string") return null;

  return { path: record.path, referrer: record.referrer ?? "" };
}

function clientIp(request: Request): string {
  const forwarded = request.headers.get("x-forwarded-for");
  const first = forwarded?.split(",")[0]?.trim();
  if (first) return first.slice(0, 64);
  const real = request.headers.get("x-real-ip")?.trim();
  if (real) return real.slice(0, 64);
  return "unknown";
}

function country(request: Request): string {
  const raw = request.headers.get("x-vercel-ip-country")?.trim() ?? "";
  return /^[a-z]{2}$/i.test(raw) ? raw.toUpperCase() : "";
}

export async function handleVisit(
  request: Request,
  dependencies: VisitDependencies,
): Promise<Response> {
  try {
    if (!isBeaconContentType(request.headers.get("content-type"))) return noContent();

    const header = (name: string): string => request.headers.get(name)?.trim() ?? "";
    if (header("sec-gpc") === "1" || header("dnt") === "1") return noContent();

    const rawAgent = header("user-agent");
    if (rawAgent === "" || isBotUserAgent(rawAgent)) return noContent();
    const userAgent = rawAgent.slice(0, VISIT_USER_AGENT_MAX);

    const raw = await readLimitedBody(request, VISIT_BODY_LIMIT_BYTES);
    if (raw === null) return noContent();

    const body = parseBody(raw);
    if (body === null) return noContent();

    const path = normaliseVisitPath(body.path);

    await dependencies.forward({
      path,
      referrer: body.referrer.slice(0, VISIT_REFERRER_MAX),
      ip: clientIp(request),
      userAgent,
      country: country(request),
      gpc: false,
    });
  } catch {
    // The API is best effort: a failure or a timeout must never change the 204 (api.md §27).
  }
  return noContent();
}
