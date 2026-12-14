"use client";

import Link from "next/link";

import { Button, ButtonLink, Card, MonoLabel } from "@superhost/ui";

export default function BookingsError({ reset }: { error: Error; reset: () => void }) {
  return (
    <div className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 py-10 md:px-6 md:py-16">
      <MonoLabel>03 / My bookings</MonoLabel>
      <Card className="mt-4 flex flex-col items-start gap-4">
        <h1 className="m-0 font-sans text-subheading font-medium text-ink">
          We could not load your bookings
        </h1>
        <p className="m-0 font-sans text-body-sm text-slate">
          The connection dropped or the service is busy. Your bookings are safe. Try again in a
          moment.
        </p>
        <div className="flex flex-wrap gap-3">
          <Button onClick={reset}>Try again</Button>
          <ButtonLink as={Link} href="/" variant="ghost">
            Back to Ebaar Homes
          </ButtonLink>
        </div>
      </Card>
    </div>
  );
}
