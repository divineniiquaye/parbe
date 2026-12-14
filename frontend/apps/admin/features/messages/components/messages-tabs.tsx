"use client";

import { useRouter } from "next/navigation";
import { useCallback } from "react";

import { Tabs, TabsList, TabsTab } from "@superhost/ui";

import { MESSAGES_TABS, type MessagesTab } from "../inbox";

/*
 * The two inbox tabs (design-tokens.md §8.8, MS-02): `Chats (n waiting)` and `Contact form`. The tab
 * lives in the URL (`?tab=`), so the server renders the chosen view and the back button works;
 * choosing a tab only pushes the next URL. Every tab bar class is a token from §3, and the bar
 * scrolls inside itself so it never widens the page at 360 px.
 */

const TAB_BAR = "w-full max-w-full overflow-x-auto sm:w-auto";
const TAB_WRAP = "mb-6 min-w-0 max-w-full";

export function MessagesTabs({
  value,
  hrefs,
  waiting,
}: {
  value: MessagesTab;
  hrefs: Record<MessagesTab, string>;
  waiting: number;
}) {
  const router = useRouter();
  const change = useCallback(
    (next: string) => {
      const tab = MESSAGES_TABS.find((item) => item === next);
      if (tab) router.push(hrefs[tab]);
    },
    [hrefs, router],
  );

  return (
    <Tabs value={value} onValueChange={change} className={TAB_WRAP}>
      <TabsList aria-label="Messages views" className={TAB_BAR}>
        <TabsTab value="chats" className="flex-1 justify-center px-2 sm:flex-none sm:px-4">
          Chats ({waiting} waiting)
        </TabsTab>
        <TabsTab value="contact" className="flex-1 justify-center px-2 sm:flex-none sm:px-4">
          Contact form
        </TabsTab>
      </TabsList>
    </Tabs>
  );
}
