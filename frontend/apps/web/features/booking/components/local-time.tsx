"use client";

import { useState } from "react";

/*
 * A hold deadline is an instant (api.md §16, `holdExpiresAt`). The market is Ghana, and the API's
 * dates are read in Africa/Accra, so the deadline is shown in Ghana time on every device. The
 * server renders a first value and the client recomputes on hydration.
 */

// dateStyle/timeStyle cannot be combined with timeZoneName (ECMA-402), so the parts are named.
const FORMAT = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
  timeZone: "Africa/Accra",
  timeZoneName: "short",
});

function formatInstant(iso: string): string {
  const date = new Date(iso);
  return Number.isNaN(date.getTime()) ? iso : FORMAT.format(date);
}

export function LocalTime({ iso, className }: { iso: string; className?: string }) {
  const [text] = useState(() => formatInstant(iso));
  return (
    <time dateTime={iso} className={className} suppressHydrationWarning>
      {text}
    </time>
  );
}
