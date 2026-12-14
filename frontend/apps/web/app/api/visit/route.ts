import { handleVisit } from "../../../features/analytics";
import { forwardPageView } from "../../../lib/api.ts";

/*
 * The visit beacon's same-origin endpoint (`api.md` §27, `data-model.md` §10.9). The browser posts
 * `{ path, referrer }` here; the handler applies GPC/DNT, the bot list and the 1 KiB cap, adds the
 * IP, user agent and country, and forwards server-to-server with the web service token. Every
 * request gets `204`, even when the API is down or slow.
 */

export const dynamic = "force-dynamic";

export function POST(request: Request): Promise<Response> {
  return handleVisit(request, { forward: forwardPageView });
}
