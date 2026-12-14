import { CheckOutButton } from "@/features/reservations";
import { StatusPill } from "@superhost/ui";
import type { ReservationSummary } from "@superhost/validation";

export function StayRow({
  stay,
  showCheckOut,
}: {
  stay: ReservationSummary;
  showCheckOut: boolean;
}) {
  const canCheckOut = showCheckOut && (stay.status === "confirmed" || stay.status === "checked_in");
  return (
    <li className="flex flex-col gap-3 border-t border-mortar py-4 first:border-t-0 first:pt-0 md:flex-row md:items-center md:justify-between">
      <div className="min-w-0">
        <p className="m-0 truncate font-sans text-body font-medium text-ink">{stay.guestName}</p>
        <p className="m-0 font-mono text-caption uppercase text-slate">
          {stay.propertyName} · {stay.channel.replaceAll("_", " ")} · {stay.guestCount} guests
        </p>
      </div>
      <div className="flex flex-wrap items-center gap-3">
        <StatusPill domain="reservation.status" status={stay.status} />
        {canCheckOut ? <CheckOutButton reservationId={stay.id} guestName={stay.guestName} /> : null}
      </div>
    </li>
  );
}

export function StayList({
  stays,
  showCheckOut,
  emptyText,
}: {
  stays: ReservationSummary[];
  showCheckOut: boolean;
  emptyText: string;
}) {
  if (stays.length === 0) {
    return (
      <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
        {emptyText}
      </p>
    );
  }
  return (
    <ul className="m-0 flex list-none flex-col p-0">
      {stays.map((stay) => (
        <StayRow key={stay.id} stay={stay} showCheckOut={showCheckOut} />
      ))}
    </ul>
  );
}
