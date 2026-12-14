import Link from "next/link";

import { GuestRestrictionPill, HoldCountdown } from "@/features/reservations";
import { formatDate } from "@/lib/dates";
import { Card, MonoLabel, SectionHeading, StatusPill } from "@superhost/ui";
import type { PendingRequests } from "@superhost/validation";

const MORE_LINK_CLASS =
  "inline-flex min-h-11 items-center font-sans text-body-sm font-medium text-ink underline underline-offset-4";

export function PendingRequestsPanel({ pending }: { pending: PendingRequests }) {
  const hidden = pending.count - pending.items.length;
  return (
    <Card
      as="section"
      size="sm"
      aria-labelledby="pending-requests-heading"
      className="flex h-full flex-col gap-3"
    >
      <div className="flex items-center justify-between gap-3">
        <SectionHeading
          as="h2"
          id="pending-requests-heading"
          className="text-subheading-lg md:text-subheading-lg"
        >
          Pending requests
        </SectionHeading>
        <Link href="/reservations?tab=requests" className={MORE_LINK_CLASS}>
          All requests
        </Link>
      </div>
      <ul className="m-0 flex list-none flex-col p-0">
        {pending.items.map((request) => (
          <li
            key={request.id}
            className="flex flex-col gap-3 border-t border-mortar py-4 first:border-t-0 first:pt-0 md:flex-row md:items-center md:justify-between"
          >
            <div className="min-w-0">
              <Link
                href={`/reservations/${request.id}`}
                className="block min-h-11 py-2 font-sans text-body font-medium text-ink underline-offset-4 hover:underline"
              >
                {request.guestName}
              </Link>
              <p className="m-0 font-mono text-caption uppercase text-slate">
                {request.bookingRef} · {request.propertyName} ·{" "}
                <span className="whitespace-nowrap">
                  {formatDate(request.checkIn)} to {formatDate(request.checkOut)}
                </span>
              </p>
            </div>
            <div className="flex flex-wrap items-center gap-3">
              <StatusPill domain="reservation.status" status="tentative" source="website" />
              {/* api.md §17.1: pending requests are a ReservationSummary plus the hold, so they
                  carry guestRestriction. The API omits it today (see docs/status/requests-L11.md);
                  the pill appears as soon as the response includes it. */}
              <GuestRestrictionPill kind={request.guestRestriction} />
              <HoldCountdown holdExpiresAt={request.holdExpiresAt} />
            </div>
          </li>
        ))}
      </ul>
      {hidden > 0 ? (
        <MonoLabel>
          {hidden} more waiting.{" "}
          <Link href="/reservations?tab=requests" className="underline underline-offset-4">
            See all requests
          </Link>
        </MonoLabel>
      ) : null}
    </Card>
  );
}
