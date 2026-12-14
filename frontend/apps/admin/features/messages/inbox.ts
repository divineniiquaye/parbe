// Plain functions with no JSX and no server imports, so inbox.test.ts can read them with node --test.
import { canSeeChat, canSeeMessages, type StaffRole } from "../../lib/roles.ts";

/*
 * The one inbox (design-tokens.md §8.8, MS-02). `/messages` holds two tabs: Chats (the default) and
 * Contact form. The tab lives in `?tab=`; the `status` parameter belongs to whichever tab is open.
 * The old /chat URLs redirect here with their query string, so links in the digest email and SMS
 * keep working (development-plan.md §17.1).
 */

export const MESSAGES_TABS = ["chats", "contact"] as const;
export type MessagesTab = (typeof MESSAGES_TABS)[number];

export function parseMessagesTab(raw: string | string[] | undefined): MessagesTab {
  const value = Array.isArray(raw) ? raw[0] : raw;
  return MESSAGES_TABS.find((tab) => tab === value) ?? "chats";
}

export function messagesHref(tab: MessagesTab, status?: string): string {
  const params = new URLSearchParams();
  if (tab === "contact") params.set("tab", "contact");
  if (status) params.set("status", status);
  const query = params.toString();
  return query ? `/messages?${query}` : "/messages";
}

export function redirectTarget(path: string, search: string): string {
  return search.length > 1 && search.startsWith("?") ? `${path}${search}` : path;
}

export function movedPermanently(target: string): Response {
  return new Response(null, { status: 308, headers: { Location: target } });
}

export function canOpenInbox(role: StaffRole): boolean {
  return canSeeChat(role) && canSeeMessages(role);
}
