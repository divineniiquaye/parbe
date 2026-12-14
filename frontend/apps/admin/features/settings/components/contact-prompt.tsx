import Link from "next/link";

import { ButtonLink, Card } from "@superhost/ui";

export function ContactPrompt({
  needsEmail,
  needsPhone,
}: {
  needsEmail: boolean;
  needsPhone: boolean;
}) {
  const message =
    needsEmail && needsPhone
      ? "Add an email and a phone so we can send booking updates and sign-in codes."
      : needsEmail
        ? "Add an email so we can send booking updates and sign-in codes."
        : "Add a phone number so we can text booking updates and sign-in codes.";
  return (
    <Card
      tone="mist"
      size="sm"
      role="status"
      className="mb-6 flex flex-wrap items-center justify-between gap-3"
    >
      <p className="m-0 font-sans text-body-sm text-ink">{message}</p>
      <ButtonLink as={Link} href="/settings" variant="ghost" size="sm">
        Add details
      </ButtonLink>
    </Card>
  );
}
