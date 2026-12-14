import type { Metadata } from "next";

import {
  emptyInboxText,
  type InboxPage,
  InboxPanel,
  type NotificationsTab,
  NotificationsTabs,
  parseNotificationsTab,
  type Preferences,
  type PushPanel,
  SettingsView,
} from "@/features/notifications";
import { getPreferences, getPushPanel, listInbox } from "@/features/notifications/server";
import { ForbiddenState, PageHeader } from "@/features/shell";
import { ApiError } from "@/lib/api";
import { getOrgContext } from "@/lib/org";
import { isOwner } from "@/lib/roles";

export const metadata: Metadata = { title: "Notifications" };

type TabData =
  | { tab: "inbox"; initial: InboxPage }
  | { tab: "settings"; push: PushPanel; preferences: Preferences };

const FORBIDDEN = "forbidden" as const;

async function readTab(tab: NotificationsTab): Promise<TabData | typeof FORBIDDEN> {
  try {
    if (tab === "settings") {
      const [push, preferences] = await Promise.all([getPushPanel(), getPreferences()]);
      return { tab, push, preferences };
    }
    return { tab, initial: await listInbox({ limit: 20 }) };
  } catch (error) {
    if (error instanceof ApiError && error.status === 403) return FORBIDDEN;
    throw error;
  }
}

/*
 * Notifications (design-tokens.md §9.6): the Inbox tab (the member's own rows, newest first) and the
 * Settings tab (this browser's push and what the member gets). Every staff role may open it; the API
 * returns each member's own rows only, and a cleaner or maintenance member sees the role sentence in
 * place of topics. A 403 from the API renders the forbidden state.
 */
export default async function NotificationsPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const context = await getOrgContext();
  const params = await searchParams;
  const tab = parseNotificationsTab(params.tab);
  const data = await readTab(tab);

  if (data === FORBIDDEN) {
    return (
      <>
        <PageHeader title="Notifications" />
        <ForbiddenState what="notifications" />
      </>
    );
  }

  // Plain-http localhost is a secure origin only in development. Read on the server, never shipped.
  const localhost = process.env.APP_ENV === "development";

  return (
    <>
      <PageHeader title="Notifications" />
      <NotificationsTabs tab={tab}>
        {data.tab === "settings" ? (
          <SettingsView
            push={data.push}
            preferences={data.preferences}
            owner={isOwner(context.role)}
            localhost={localhost}
          />
        ) : (
          <InboxPanel initial={data.initial} emptyText={emptyInboxText(context.role)} />
        )}
      </NotificationsTabs>
    </>
  );
}
