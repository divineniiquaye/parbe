import Link from "next/link";

import { MonoLabel } from "@superhost/ui";
import type { PublicPropertySummary } from "@superhost/validation";

import { PropertyCard } from "../../homes";
import { spacesSection } from "../content";
import { Reveal } from "./reveal";

const SEE_ALL_ACTION = (
  <Link
    href="/spaces"
    className="inline-flex min-h-11 items-center font-sans text-body-sm font-medium text-clay underline underline-offset-4"
  >
    {spacesSection.seeAll}
  </Link>
);

export function SpacesSection({ spaces }: { spaces: PublicPropertySummary[] }) {
  if (spaces.length === 0) return null;
  return (
    <section
      id="spaces"
      aria-labelledby="spaces-title"
      className="mx-auto max-w-[calc(var(--container-page)+3rem)] px-4 pb-20 md:px-6"
    >
      <div className="flex flex-col gap-3">
        <MonoLabel>{spacesSection.label}</MonoLabel>
        <h2
          id="spaces-title"
          className="m-0 font-display text-[clamp(48px,7vw,80px)] uppercase leading-[0.9] tracking-[-0.03em] text-ink"
        >
          {spacesSection.title}
        </h2>
        <p className="m-0 max-w-[56ch] font-sans text-subheading text-slate">
          {spacesSection.intro}
        </p>
      </div>

      <ul className="m-0 mt-10 grid list-none gap-6 p-0 sm:grid-cols-2 lg:grid-cols-3">
        {spaces.slice(0, 3).map((space) => (
          <li key={space.slug} className="flex">
            <Reveal className="w-full">
              <PropertyCard property={space} titleAs="h3" />
            </Reveal>
          </li>
        ))}
      </ul>
      <div className="mt-10">{SEE_ALL_ACTION}</div>
    </section>
  );
}
