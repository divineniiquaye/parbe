"use client";

import { useRouter } from "next/navigation";
import { type ReactNode, useCallback } from "react";

import { Tabs, TabsList, TabsPanel, TabsTab } from "@superhost/ui";

import {
  NOTIFICATIONS_TAB_LABEL,
  NOTIFICATIONS_TABS,
  notificationsHref,
  type NotificationsTab,
  parseNotificationsTab,
} from "../tabs";

export function NotificationsTabs({
  tab,
  children,
}: {
  tab: NotificationsTab;
  children: ReactNode;
}) {
  const router = useRouter();
  const onValueChange = useCallback(
    (value: unknown) => {
      const next = parseNotificationsTab(typeof value === "string" ? value : undefined);
      router.push(notificationsHref(next), { scroll: false });
    },
    [router],
  );
  return (
    <Tabs value={tab} onValueChange={onValueChange} className="flex min-w-0 flex-col gap-6">
      <TabsList aria-label="Notifications sections">
        {NOTIFICATIONS_TABS.map((name) => (
          <TabsTab key={name} value={name}>
            {NOTIFICATIONS_TAB_LABEL[name]}
          </TabsTab>
        ))}
      </TabsList>
      <TabsPanel value={tab} className="min-w-0">
        {children}
      </TabsPanel>
    </Tabs>
  );
}
