import "server-only";
import { guestApi } from "../../lib/api";
import { appEnv } from "../../lib/env";
import { PAGE_ROWS } from "./feed.ts";
import { GUEST_NOTIFICATIONS, GUEST_PREFERENCES, GUEST_PUSH } from "./routes.ts";
import type { FeedPage, Preferences, PushPanel } from "./types.ts";

/*
 * What `/account/notifications` renders (api.md §32.6 to §32.8): the first page of the guest's feed,
 * their preferences and the website's push status. Every call carries the guest's own token through
 * `guestApi`, so a signed-out visitor is sent to sign in by the page's proxy and the API's 401.
 */
export async function loadNotificationsPage() {
  const [feed, preferences, push] = await Promise.all([
    guestApi<FeedPage>(GUEST_NOTIFICATIONS, { query: { limit: PAGE_ROWS } }),
    guestApi<Preferences>(GUEST_PREFERENCES),
    guestApi<PushPanel>(GUEST_PUSH),
  ]);
  // Plain-http localhost is a secure origin only in development. Read on the server, never shipped.
  return { feed, preferences, push, localhost: appEnv === "development" };
}
