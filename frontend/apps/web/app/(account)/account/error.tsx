"use client";

import { Button, Card, MonoLabel } from "@parbe/ui";

function goHome() {
  window.location.assign("/");
}

export default function AccountError({ reset }: { error: Error; reset: () => void }) {
  return (
    <div className="mx-auto flex w-full max-w-[720px] flex-col gap-4 px-4 py-10 md:px-6 md:py-16">
      <MonoLabel>Account</MonoLabel>
      <Card className="flex flex-col gap-4">
        <h1 className="m-0 font-sans text-subheading font-medium text-ink">
          We could not open your account
        </h1>
        <p className="m-0 font-sans text-body-sm text-slate">
          The connection dropped or the service is busy. Try again in a moment.
        </p>
        <div className="flex flex-wrap gap-3">
          <Button type="button" onClick={reset}>
            Try again
          </Button>
          <Button type="button" variant="ghost" onClick={goHome}>
            Back to Parbe
          </Button>
        </div>
      </Card>
    </div>
  );
}
