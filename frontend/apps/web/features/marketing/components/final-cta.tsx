import Link from "next/link";

import { Mark } from "@superhost/brand";
import { ButtonLink, DisplayHeading } from "@superhost/ui";

import { finalCta } from "../content";

export function FinalCta() {
  return (
    <section aria-labelledby="final-title" data-tone="ink" className="bg-ink text-paper">
      <div className="mx-auto flex max-w-[calc(var(--container-page)+3rem)] flex-col gap-10 px-4 py-20 md:px-6 md:py-24 lg:flex-row lg:items-end lg:justify-between">
        <div className="flex flex-col items-start gap-8">
          <DisplayHeading as="h2" size="lg" id="final-title" className="text-terracotta">
            {finalCta.title}
          </DisplayHeading>
          <ButtonLink as={Link} prefetch={false} href="/homes" variant="inverse">
            {finalCta.cta}
          </ButtonLink>
        </div>
        <span data-visual="mark" className="hidden sm:block">
          <Mark variant="inverse" decorative className="block h-24 w-24 lg:h-40 lg:w-40" />
        </span>
      </div>
    </section>
  );
}
