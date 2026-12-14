"use client";

import { useRouter } from "next/navigation";
import { useCallback } from "react";

import { Tabs, TabsList, TabsTab } from "@superhost/ui";

import { ANALYTICS_TAB_BAR, ANALYTICS_TAB_WRAP } from "../layout";
import { ANALYTICS_TAB_LABELS, ANALYTICS_TABS, type AnalyticsTab } from "../range";

export function AnalyticsTabs({
  value,
  hrefs,
}: {
  value: AnalyticsTab;
  hrefs: Record<AnalyticsTab, string>;
}) {
  const router = useRouter();
  const change = useCallback(
    (next: string) => {
      const tab = ANALYTICS_TABS.find((item) => item === next);
      if (tab) router.push(hrefs[tab]);
    },
    [hrefs, router],
  );

  return (
    <Tabs value={value} onValueChange={change} className={ANALYTICS_TAB_WRAP}>
      <TabsList aria-label="Analytics views" className={ANALYTICS_TAB_BAR}>
        {ANALYTICS_TABS.map((tab) => (
          <TabsTab
            key={tab}
            value={tab}
            className="flex-1 justify-center px-2 sm:flex-none sm:px-4"
          >
            {ANALYTICS_TAB_LABELS[tab]}
          </TabsTab>
        ))}
      </TabsList>
    </Tabs>
  );
}
