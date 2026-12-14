"use client";

import { useRouter } from "next/navigation";
import { type ReactNode, useCallback } from "react";

import { Tabs, TabsList, TabsPanel, TabsTab } from "@superhost/ui";

import {
  INTEGRATION_TABS,
  type IntegrationTab,
  parseIntegrationTab,
  TAB_LABEL,
  tabHref,
} from "../tabs";

export function IntegrationTabs({ tab, children }: { tab: IntegrationTab; children: ReactNode }) {
  const router = useRouter();
  const onValueChange = useCallback(
    (value: unknown) => {
      const next = parseIntegrationTab(typeof value === "string" ? value : undefined);
      router.push(tabHref(next), { scroll: false });
    },
    [router],
  );
  return (
    <Tabs value={tab} onValueChange={onValueChange} className="flex min-w-0 flex-col gap-6">
      <TabsList aria-label="Integrations sections">
        {INTEGRATION_TABS.map((name) => (
          <TabsTab key={name} value={name}>
            {TAB_LABEL[name]}
          </TabsTab>
        ))}
      </TabsList>
      <TabsPanel value={tab} className="min-w-0">
        {children}
      </TabsPanel>
    </Tabs>
  );
}
