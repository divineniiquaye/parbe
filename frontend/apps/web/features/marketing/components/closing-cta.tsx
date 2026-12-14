import Link from "next/link";

import { ButtonLink, DisplayHeading } from "@superhost/ui";

interface CtaLink {
  href: string;
  label: string;
}

export function ClosingCta({
  id,
  title,
  primary,
  secondary,
}: {
  id: string;
  title: string;
  primary: CtaLink;
  secondary?: CtaLink;
}) {
  return (
    <section aria-labelledby={id} data-tone="ink" className="bg-ink text-paper">
      <div className="mx-auto flex max-w-[calc(var(--container-page)+3rem)] flex-col items-start gap-8 px-4 py-20 md:px-6 md:py-24">
        <DisplayHeading as="h2" size="lg" id={id} className="text-terracotta text-balance">
          {title}
        </DisplayHeading>
        <div className="flex flex-wrap items-center gap-x-8 gap-y-4">
          <ButtonLink as={Link} prefetch={false} href={primary.href} variant="inverse">
            {primary.label}
          </ButtonLink>
          {secondary ? (
            <Link
              prefetch={false}
              href={secondary.href}
              className="inline-flex min-h-11 items-center font-sans text-body font-medium text-sandy underline underline-offset-4 hover:text-paper motion-reduce:transition-none"
            >
              {secondary.label}
            </Link>
          ) : null}
        </div>
      </div>
    </section>
  );
}
