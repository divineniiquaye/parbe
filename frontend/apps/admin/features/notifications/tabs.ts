/* The page's two tabs (design-tokens.md §9.6). The state lives in `?tab=`; anything unknown reads as the inbox. */

export const NOTIFICATIONS_TABS = ["inbox", "settings"] as const;
export type NotificationsTab = (typeof NOTIFICATIONS_TABS)[number];

export const DEFAULT_NOTIFICATIONS_TAB: NotificationsTab = "inbox";

export const NOTIFICATIONS_TAB_LABEL: Record<NotificationsTab, string> = {
  inbox: "Inbox",
  settings: "Settings",
};

const PATH = "/notifications";

export function parseNotificationsTab(raw: string | string[] | undefined): NotificationsTab {
  const value = Array.isArray(raw) ? undefined : raw;
  return NOTIFICATIONS_TABS.find((tab) => tab === value) ?? DEFAULT_NOTIFICATIONS_TAB;
}

export function notificationsHref(tab: NotificationsTab): string {
  return tab === DEFAULT_NOTIFICATIONS_TAB ? PATH : `${PATH}?tab=${tab}`;
}
