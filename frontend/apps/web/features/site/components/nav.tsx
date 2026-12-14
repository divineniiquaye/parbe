import Link from "next/link";

import { Logo } from "@parbe/brand";
import { ButtonLink } from "@parbe/ui";

export function Nav() {
  return (
    <header className="sticky top-0 z-30 border-b border-mortar bg-canvas">
      <div className="mx-auto flex w-full max-w-[calc(var(--container-page)+3rem)] items-center justify-between gap-4 px-4 py-4 md:px-6">
        <Link href="/" aria-label="Parbe home" className="inline-flex min-h-11 items-center">
          <Logo variant="lockup" tone="dark" className="text-subheading-lg" />
        </Link>
        <nav aria-label="Primary" className="flex items-center gap-2">
          <ButtonLink as={Link} href="/sign-in" variant="ghost" size="sm">
            Sign in
          </ButtonLink>
          <ButtonLink as={Link} href="/sign-up" size="sm">
            Create account
          </ButtonLink>
        </nav>
      </div>
    </header>
  );
}
