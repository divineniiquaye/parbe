import Link from "next/link";

import { ButtonLink, Card } from "@superhost/ui";

/*
 * The staff notice for the sign-in code on new devices (SEC-02). Shown to every staff member while
 * their switch is off. It blocks nothing and goes away once the switch is on.
 */
export function DeviceCodeNotice({ enabled }: { enabled: boolean }) {
  if (enabled) return null;
  return (
    <Card size="sm" className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
      <p className="m-0 max-w-[60ch] font-sans text-body-sm text-ink">
        Ask for a sign-in code on new devices. It protects your portal account if your password is
        ever known to someone else. Nothing is blocked while it is off.
      </p>
      <ButtonLink as={Link} href="/settings" variant="ghost" size="sm">
        Open security settings
      </ButtonLink>
    </Card>
  );
}
