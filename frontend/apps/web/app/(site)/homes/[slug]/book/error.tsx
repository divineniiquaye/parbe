"use client";

import Link from "next/link";

import { Button, ButtonLink, Card, MonoLabel } from "@superhost/ui";

export default function BookError({ reset }: { error: Error; reset: () => void }) {
  return (
    <div className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 py-10 md:px-6 md:py-16">
      <MonoLabel>02 / Request to book</MonoLabel>
      <Card className="mt-4 flex flex-col items-start gap-4">
        <h1 className="m-0 font-sans text-subheading font-medium text-ink">
          We could not open the booking form
        </h1>
        <p className="m-0 font-sans text-body-sm text-slate">
          Nothing was sent and nothing is held. Try again, or contact us and we will take the
          request by phone or email.
        </p>
        <div className="flex flex-wrap gap-3">
          <Button onClick={reset}>Try again</Button>
          <ButtonLink as={Link} href="/homes" variant="ghost">
            All properties
          </ButtonLink>
        </div>
      </Card>
    </div>
  );
}
