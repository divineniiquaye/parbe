import type { Metadata } from "next";

import { DisplayHeading, MonoLabel } from "@superhost/ui";

import { NotificationsView } from "../../../../features/notifications";
import { loadNotificationsPage } from "../../../../features/notifications/page-data";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Notifications — Ebaar Homes",
  robots: { index: false, follow: false },
};

export default async function NotificationsPage() {
  const { feed, preferences, push, localhost } = await loadNotificationsPage();

  return (
    <div className="mx-auto flex w-full max-w-[720px] flex-col gap-4 px-4 py-10 md:px-6 md:py-16">
      <header className="mb-2 flex flex-col gap-3">
        <MonoLabel>04 / Account</MonoLabel>
        <DisplayHeading as="h1" size="md">
          Notifications
        </DisplayHeading>
        <p className="m-0 font-sans text-body-sm text-slate">
          Booking updates, payment receipts and chat replies, and how we reach you about them.
        </p>
      </header>
      <NotificationsView feed={feed} preferences={preferences} push={push} localhost={localhost} />
    </div>
  );
}
