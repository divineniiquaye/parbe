import type { Metadata } from "next";
import Link from "next/link";

import { ButtonLink, DisplayHeading, MonoLabel } from "@superhost/ui";

import { Footer, Nav } from "../features/marketing";

export const metadata: Metadata = {
  title: "Page not found — Ebaar Homes",
  robots: { index: false, follow: false },
};

export default function NotFound() {
  return (
    <div className="flex min-h-dvh flex-col">
      <Nav />
      <main
        id="main"
        className="mx-auto flex min-h-[60dvh] w-full max-w-[calc(var(--container-page)+3rem)] flex-1 flex-col items-start justify-center gap-6 px-4 py-20 md:px-6"
      >
        <MonoLabel>404 / NOT FOUND</MonoLabel>
        <DisplayHeading as="h1" size="lg">
          This page is not here.
        </DisplayHeading>
        <p className="m-0 max-w-prose font-sans text-subheading-lg text-slate">
          The link may be old, or the page moved. Start again from our apartments.
        </p>
        <div className="flex flex-wrap items-center gap-3">
          <ButtonLink as={Link} href="/homes">
            See our apartments
          </ButtonLink>
          <ButtonLink as={Link} href="/" variant="ghost">
            Back to home
          </ButtonLink>
        </div>
      </main>
      <Footer />
    </div>
  );
}
