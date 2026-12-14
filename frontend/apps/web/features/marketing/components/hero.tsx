import Link from "next/link";

import { DisplayHeading, Mark } from "@superhost/ui";
import type { PublicPropertySummary } from "@superhost/validation";

import { money } from "../../../lib/format";
import { PropertyPhoto } from "../../homes";
import { hero } from "../content";
import { HeroSearch } from "./hero-search";

function HeroPhoto({ property }: { property: PublicPropertySummary | null }) {
  if (!property) {
    return (
      <div className="flex aspect-[16/10] flex-col items-center justify-center gap-3 rounded-t-card-lg bg-sand p-6 text-center xl:aspect-[4/5]">
        <Mark variant="mono" decorative className="size-12 text-ink/20" />
        <p className="m-0 max-w-[24ch] font-sans text-body-sm text-ink">{hero.photoPlaceholder}</p>
      </div>
    );
  }

  return (
    <Link
      prefetch={false}
      href={`/homes/${property.slug}`}
      className="relative block overflow-hidden rounded-t-card-lg"
    >
      <PropertyPhoto
        photo={property.coverPhoto}
        title={property.title}
        sizes="(min-width: 1280px) 460px, 100vw"
        priority
        className="aspect-[16/10] rounded-t-card-lg rounded-b-none xl:aspect-[4/5]"
      />
      <span className="absolute bottom-4 left-4 flex max-w-[calc(100%-2rem)] flex-col gap-0.5 rounded-tag bg-ink px-3 py-2 text-paper">
        <span className="truncate font-mono text-caption uppercase">{property.title}</span>
        <span className="font-mono text-caption uppercase text-sandy">
          From {money(property.nightlyPriceMinor, property.currency)} / night
        </span>
      </span>
    </Link>
  );
}

export function Hero({ homes, today }: { homes: PublicPropertySummary[]; today: string }) {
  return (
    <section
      id="top"
      aria-labelledby="hero-title"
      data-enter
      className="mx-auto grid max-w-[calc(var(--container-page)+3rem)] items-center gap-10 px-4 pt-8 pb-20 md:px-6 xl:grid-cols-[minmax(0,1.15fr)_minmax(0,1fr)] xl:gap-12 xl:pt-10"
    >
      <div className="flex flex-col items-start gap-6">
        <p className="m-0 font-mono text-caption uppercase tracking-[0.08em] text-slate">
          {hero.label}
        </p>
        <DisplayHeading as="h1" size="xl" id="hero-title" className="text-ink">
          {hero.headline.map((line) => (
            <span key={line} className="block">
              {line}
            </span>
          ))}
        </DisplayHeading>
        <p className="m-0 max-w-[38rem] font-sans text-subheading-lg text-slate">{hero.sub}</p>
        <div className="w-full">
          <HeroSearch today={today} />
        </div>
      </div>
      <HeroPhoto property={homes[0] ?? null} />
    </section>
  );
}
