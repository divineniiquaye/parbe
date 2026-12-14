"use client";

import Link from "next/link";

import { Button, ButtonLink, Card, MonoLabel } from "@superhost/ui";

export default function PropertyError({ reset }: { error: Error; reset: () => void }) {
  return (
    <div className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 py-10 md:px-6 md:py-16">
      <MonoLabel>01 / Our apartments</MonoLabel>
      <Card className="mt-4 flex flex-col items-start gap-4">
        <h1 className="m-0 font-sans text-subheading font-medium text-ink">
          We could not open this property
        </h1>
        <p className="m-0 font-sans text-body-sm text-slate">
          The connection dropped or the service is busy. Try again in a moment, or look at our other
          properties.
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
