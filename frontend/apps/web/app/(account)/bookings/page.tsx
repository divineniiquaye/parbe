import type { Metadata } from "next";
import Link from "next/link";

import { ButtonLink, DisplayHeading, EmptyState, MonoLabel } from "@superhost/ui";
import type { GuestBooking } from "@superhost/validation";

import { BookingCard, type BookingsTab, BookingsTabs } from "../../../features/account";
import { guestApi } from "../../../lib/api";

export const dynamic = "force-dynamic";

const FIND_A_HOME_ACTION = (
  <ButtonLink as={Link} href="/homes" variant="ghost" size="sm">
    Find an apartment
  </ButtonLink>
);

export const metadata: Metadata = {
  title: "My bookings — Ebaar Homes",
  robots: { index: false, follow: false },
};

export default async function BookingsPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const query = await searchParams;
  const tab: BookingsTab =
    (Array.isArray(query.tab) ? query.tab[0] : query.tab) === "past" ? "past" : "upcoming";

  const bookings = await guestApi<{ data: GuestBooking[] }>(`/v1/guest/bookings?scope=${tab}`);

  return (
    <div className="mx-auto flex w-full max-w-[calc(var(--container-page)+3rem)] flex-col gap-4 px-4 py-10 md:px-6 md:py-16">
      <header className="mb-2 flex flex-col gap-3">
        <MonoLabel>03 / My bookings</MonoLabel>
        <DisplayHeading as="h1" size="md">
          My bookings
        </DisplayHeading>
        <p className="m-0 max-w-[62ch] font-sans text-body-sm text-slate">
          Requests we are holding, stays we have confirmed, and everything you have completed.
        </p>
      </header>

      <BookingsTabs value={tab} />

      {bookings.data.length === 0 ? (
        <EmptyState
          label={tab === "upcoming" ? "NO UPCOMING STAYS" : "NO PAST STAYS"}
          action={FIND_A_HOME_ACTION}
        >
          {tab === "upcoming"
            ? "You have no stays booked. Pick an apartment and send a request; we answer within 24 hours."
            : "Completed and cancelled stays will appear here."}
        </EmptyState>
      ) : (
        <ul className="m-0 flex list-none flex-col gap-4 p-0">
          {bookings.data.map((booking) => (
            <li key={booking.ref}>
              <BookingCard booking={booking} />
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
