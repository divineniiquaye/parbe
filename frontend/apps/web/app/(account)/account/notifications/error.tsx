"use client";

import { Button, Card, MonoLabel } from "@superhost/ui";

function goHome() {
  window.location.assign("/");
}

export default function NotificationsError({ reset }: { error: Error; reset: () => void }) {
  return (
    <div className="mx-auto flex w-full max-w-[720px] flex-col gap-4 px-4 py-10 md:px-6 md:py-16">
      <MonoLabel>04 / Account</MonoLabel>
      <Card className="flex flex-col gap-4">
        <h1 className="m-0 font-sans text-subheading font-medium text-ink">
          We could not open your notifications
        </h1>
        <p className="m-0 font-sans text-body-sm text-slate">
          The connection dropped or the service is busy. Your bookings are safe. Try again in a
          moment.
        </p>
        <div className="flex flex-wrap gap-3">
          <Button type="button" onClick={reset}>
            Try again
          </Button>
          <Button type="button" variant="ghost" onClick={goHome}>
            Back to Ebaar Homes
          </Button>
        </div>
      </Card>
    </div>
  );
}
