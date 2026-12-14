import Link from "next/link";

import { Card, MonoLabel, StatusPill } from "@superhost/ui";
import type { GuestBooking } from "@superhost/validation";

import { dateLabel, locationLabel, stayLengthLabel, stayRangeLabel } from "../../../lib/format";
import { PropertyPhoto } from "../../homes";

export function BookingCard({ booking }: { booking: GuestBooking }) {
  return (
    <Link href={`/bookings/${booking.ref}`} className="block rounded-card">
      <Card className="flex gap-4 p-4 transition-colors duration-fast ease-out-quart hover:bg-mist motion-reduce:transition-none sm:gap-5 sm:p-5">
        <PropertyPhoto
          photo={booking.property.coverPhoto}
          title={booking.property.title}
          sizes="(min-width: 640px) 144px, 96px"
          className="h-24 w-24 shrink-0 rounded-card-sm sm:h-28 sm:w-36"
        />
        <div className="flex min-w-0 flex-1 flex-col gap-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <MonoLabel>{locationLabel(booking.property.location)}</MonoLabel>
            <StatusPill domain="guest.booking" status={booking.status} />
          </div>
          <h2 className="m-0 font-sans text-subheading font-book uppercase leading-[1.2] text-ink">
            {booking.property.title}
          </h2>
          <p className="m-0 font-mono text-body-sm text-ink">
            {booking.sameDay
              ? dateLabel(booking.checkIn)
              : stayRangeLabel(booking.checkIn, booking.checkOut)}
            {booking.sameDay && booking.startTime && booking.endTime
              ? ` · ${booking.startTime}–${booking.endTime}`
              : ""}
            <span className="text-slate">
              {" "}
              · {stayLengthLabel(booking.nights, booking.property.kind)}
            </span>
          </p>
          <p className="m-0 font-mono text-caption uppercase text-slate">Ref {booking.ref}</p>
        </div>
      </Card>
    </Link>
  );
}
