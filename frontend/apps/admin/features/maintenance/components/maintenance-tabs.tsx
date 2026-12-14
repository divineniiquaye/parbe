"use client";

import { useRouter } from "next/navigation";
import { useCallback } from "react";

import { Tabs, TabsList, TabsTab } from "@superhost/ui";

export type MaintenanceTab = "tickets" | "bills";

export function MaintenanceTabs({
  value,
  hrefs,
}: {
  value: MaintenanceTab;
  hrefs: Record<MaintenanceTab, string>;
}) {
  const router = useRouter();
  const change = useCallback(
    (next: string) => {
      if (next === "tickets" || next === "bills") router.push(hrefs[next]);
    },
    [hrefs, router],
  );

  return (
    <Tabs value={value} onValueChange={change} className="mb-6 min-w-0 max-w-full">
      <TabsList
        aria-label="Maintenance views"
        className="w-full max-w-full overflow-x-auto sm:w-auto"
      >
        <TabsTab value="tickets" className="flex-1 justify-center px-2 sm:flex-none sm:px-4">
          Tickets
        </TabsTab>
        <TabsTab value="bills" className="flex-1 justify-center px-2 sm:flex-none sm:px-4">
          Bills &amp; repairs
        </TabsTab>
      </TabsList>
    </Tabs>
  );
}
