import type { Metadata } from "next";
import Link from "next/link";

import { ButtonLink, Card, DisplayHeading, MonoLabel } from "@superhost/ui";

export const metadata: Metadata = {
  title: "Property not found — Ebaar Homes",
  robots: { index: false, follow: false },
};

export default function PropertyNotFound() {
  return (
    <div className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 py-16 md:px-6 md:py-24">
      <MonoLabel>404 / Property not found</MonoLabel>
      <Card className="mt-4 flex flex-col items-start gap-5">
        <DisplayHeading as="h1" size="md">
          This property is not on the site.
        </DisplayHeading>
        <p className="m-0 max-w-[56ch] font-sans text-subheading-lg text-slate">
          The link may be old, or the apartment is not taking guests right now. Our other apartments
          are a click away.
        </p>
        <ButtonLink as={Link} href="/homes">
          See our properties
        </ButtonLink>
      </Card>
    </div>
  );
}
