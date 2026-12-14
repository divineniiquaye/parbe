"use client";

import Link from "next/link";
import { useEffect } from "react";

import { Button, ButtonLink, Card, DisplayHeading, MonoLabel } from "@superhost/ui";

export function ErrorPanel({
  error,
  reset,
}: {
  error: Error & { digest?: string };
  reset: () => void;
}) {
  useEffect(() => {
    // Reported by the framework; the digest is what support can match to server logs.
    if (error.digest) {
      // oxlint-disable-next-line no-console -- client error digest for support, no page data
      console.error("render failed", error.digest);
    }
  }, [error.digest]);

  return (
    <Card role="alert" className="flex flex-col items-start gap-4 md:p-8">
      <MonoLabel>Error</MonoLabel>
      <DisplayHeading as="h1" size="md" className="text-heading md:text-heading-lg">
        Something broke
      </DisplayHeading>
      <p className="m-0 max-w-prose font-sans text-body text-slate">
        This page did not load. Try again. If it keeps happening, check the API status and sign in
        again.
      </p>
      {error.digest ? <MonoLabel>Reference {error.digest}</MonoLabel> : null}
      <div className="mt-2 flex flex-wrap gap-3">
        <Button onClick={reset}>Try again</Button>
        <ButtonLink as={Link} href="/dashboard" variant="ghost">
          Go to dashboard
        </ButtonLink>
      </div>
    </Card>
  );
}
