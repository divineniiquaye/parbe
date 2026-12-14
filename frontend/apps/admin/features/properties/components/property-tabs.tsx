"use client";

import type { ReactNode } from "react";

import { Tabs, TabsList, TabsPanel, TabsTab } from "@superhost/ui";

export interface PropertyTab {
  value: string;
  label: string;
  content: ReactNode;
}

export function PropertyTabs({ tabs }: { tabs: PropertyTab[] }) {
  const first = tabs[0];
  if (!first) return null;
  return (
    <Tabs defaultValue={first.value} className="flex flex-col gap-6">
      <TabsList aria-label="Property sections">
        {tabs.map((tab) => (
          <TabsTab key={tab.value} value={tab.value}>
            {tab.label}
          </TabsTab>
        ))}
      </TabsList>
      {tabs.map((tab) => (
        <TabsPanel key={tab.value} value={tab.value} className="outline-none">
          {tab.content}
        </TabsPanel>
      ))}
    </Tabs>
  );
}
