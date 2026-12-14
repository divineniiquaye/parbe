import Link from "next/link";

import { ButtonLink, Card, DisplayHeading, MonoLabel } from "@superhost/ui";

export default function BookingNotFound() {
  return (
    <div className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 py-16 md:px-6 md:py-24">
      <MonoLabel>404 / Booking not found</MonoLabel>
      <Card className="mt-4 flex flex-col items-start gap-5">
        <DisplayHeading as="h1" size="md">
          This booking is not here
        </DisplayHeading>
        <p className="m-0 max-w-[56ch] font-sans text-subheading-lg text-slate">
          The reference may be wrong, or the booking belongs to another account. Your own bookings
          are under My bookings.
        </p>
        <ButtonLink as={Link} href="/bookings">
          My bookings
        </ButtonLink>
      </Card>
    </div>
  );
}
