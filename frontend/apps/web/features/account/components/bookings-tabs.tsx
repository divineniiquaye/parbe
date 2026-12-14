"use client";

import { useRouter } from "next/navigation";
import { useCallback } from "react";

import { Tabs, TabsList, TabsTab } from "@superhost/ui";

export type BookingsTab = "upcoming" | "past";

export function BookingsTabs({ value }: { value: BookingsTab }) {
  const router = useRouter();
  const change = useCallback(
    (next: string) => {
      router.push(next === "past" ? "/bookings?tab=past" : "/bookings");
    },
    [router],
  );

  return (
    <Tabs value={value} onValueChange={change} className="mb-6">
      <TabsList aria-label="Booking lists">
        <TabsTab value="upcoming">Upcoming</TabsTab>
        <TabsTab value="past">Past</TabsTab>
      </TabsList>
    </Tabs>
  );
}
