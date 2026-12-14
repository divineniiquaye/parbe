import Link from "next/link";

import { ButtonLink, EmptyState, MonoLabel } from "@superhost/ui";
import type { PublicPropertySummary } from "@superhost/validation";

import { PropertyCard } from "../../homes";
import { homesSection } from "../content";
import { Reveal } from "./reveal";

const CONTACT_ACTION = (
  <ButtonLink as={Link} prefetch={false} href="/contact" variant="ghost" size="sm">
    Contact us
  </ButtonLink>
);

const SEE_ALL_ACTION = (
  <ButtonLink as={Link} prefetch={false} href="/homes" variant="ghost">
    {homesSection.seeAll}
  </ButtonLink>
);

export function HomesSection({ homes }: { homes: PublicPropertySummary[] }) {
  return (
    <section
      id="homes"
      aria-labelledby="homes-title"
      className="mx-auto max-w-[calc(var(--container-page)+3rem)] px-4 pb-20 md:px-6"
    >
      <div className="flex flex-col gap-3">
        <MonoLabel>{homesSection.label}</MonoLabel>
        <h2
          id="homes-title"
          className="m-0 font-display text-[clamp(48px,7vw,80px)] uppercase leading-[0.9] tracking-[-0.03em] text-ink"
        >
          {homesSection.title}
        </h2>
        <p className="m-0 max-w-[56ch] font-sans text-subheading text-slate">
          {homesSection.intro}
        </p>
      </div>

      {homes.length === 0 ? (
        <EmptyState className="mt-10" label="APARTMENTS SOON" action={CONTACT_ACTION}>
          {homesSection.empty}
        </EmptyState>
      ) : (
        <>
          <ul className="m-0 mt-10 grid list-none gap-6 p-0 sm:grid-cols-2 lg:grid-cols-3">
            {homes.slice(0, 6).map((home) => (
              <li key={home.slug} className="flex">
                <Reveal className="w-full">
                  <PropertyCard property={home} titleAs="h3" />
                </Reveal>
              </li>
            ))}
          </ul>
          <div className="mt-10">{SEE_ALL_ACTION}</div>
        </>
      )}
    </section>
  );
}
