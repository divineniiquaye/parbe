import type { Metadata } from "next";
import Link from "next/link";

import { Logo } from "@superhost/brand";
import { ButtonLink, Card, DisplayHeading, MonoLabel } from "@superhost/ui";

export const metadata: Metadata = { title: "Not found" };

export default function RootNotFound() {
  return (
    <div className="min-h-dvh p-3 md:p-6">
      <main id="main" className="mx-auto mt-[12vh] w-full max-w-[560px]">
        <Card className="flex flex-col gap-4 md:p-8">
          <Logo variant="lockup" tone="dark" className="text-subheading-lg" />
          <MonoLabel>404</MonoLabel>
          <DisplayHeading as="h1" size="md" className="text-heading md:text-heading-lg">
            Not found
          </DisplayHeading>
          <p className="m-0 font-sans text-body text-slate">
            That page does not exist. Check the address, or go back to the dashboard.
          </p>
          <div className="flex flex-wrap gap-3">
            <ButtonLink as={Link} href="/dashboard">
              Go to dashboard
            </ButtonLink>
            <ButtonLink as={Link} href="/sign-in" variant="ghost">
              Sign in
            </ButtonLink>
          </div>
        </Card>
      </main>
    </div>
  );
}
