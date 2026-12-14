"use client";

import Link from "next/link";

import { Button, ButtonLink, Card, MonoLabel } from "@superhost/ui";

export default function HomesError({ reset }: { error: Error; reset: () => void }) {
  return (
    <div className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 py-10 md:px-6 md:py-16">
      <MonoLabel>01 / Our apartments</MonoLabel>
      <Card className="mt-4 flex flex-col items-start gap-4">
        <h1 className="m-0 font-sans text-subheading font-medium text-ink">
          We could not load our apartments
        </h1>
        <p className="m-0 font-sans text-body-sm text-slate">
          The connection dropped or the service is busy. Try again in a moment, or contact us and we
          will help you find a home.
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
