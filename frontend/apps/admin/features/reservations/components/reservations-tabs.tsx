"use client";

import { useRouter } from "next/navigation";
import { useCallback } from "react";

import { Tabs, TabsList, TabsTab } from "@superhost/ui";

export type ReservationsTab = "all" | "requests";

export function ReservationsTabs({
  value,
  allHref,
  requestsHref,
  requestsCount,
  requestsMore,
}: {
  value: ReservationsTab;
  allHref: string;
  requestsHref: string;
  requestsCount: number;
  requestsMore: boolean;
}) {
  const router = useRouter();
  const change = useCallback(
    (next: string) => {
      router.push(next === "requests" ? requestsHref : allHref);
    },
    [allHref, requestsHref, router],
  );

  return (
    <Tabs value={value} onValueChange={change} className="mb-6">
      <TabsList aria-label="Reservation views">
        <TabsTab value="all">All stays</TabsTab>
        <TabsTab value="requests">
          Requests
          {requestsCount > 0 ? (
            <>
              <span
                aria-hidden="true"
                className="ml-1.5 inline-flex min-w-6 items-center justify-center rounded-pill border border-current px-1.5 font-mono text-caption"
              >
                {requestsCount}
                {requestsMore ? "+" : ""}
              </span>
              <span className="sr-only"> {requestsCount} waiting</span>
            </>
          ) : null}
        </TabsTab>
      </TabsList>
    </Tabs>
  );
}
