import Image from "next/image";
import Link from "next/link";

import { ButtonLink, Mark, Tag } from "@superhost/ui";

import type { ExperienceCardItem } from "../experiences";

/*
 * One experience on /experiences (design-tokens.md §8.3): a 3:2 photograph with the `ON REQUEST`
 * tag, the title and summary line, the mono price line and a ghost "Ask about this". A row the
 * admin has not photographed gets the sand brand panel with the mark, never a stock image (§6).
 * Plain markup, so the page renders it on the server and the carousel can move it in the browser.
 */

export function ExperienceCard({
  item,
  tag,
  askLabel,
}: {
  item: ExperienceCardItem;
  tag: string;
  askLabel: string;
}) {
  return (
    <article className="flex h-full flex-col overflow-hidden rounded-card border-[1.5px] border-taupe/40 bg-paper">
      <div className="relative aspect-[3/2] overflow-hidden bg-sand">
        {item.imageUrl ? (
          <Image
            src={item.imageUrl}
            alt={item.alt}
            fill
            sizes="(min-width: 1280px) 384px, (min-width: 768px) 46vw, 85vw"
            className="object-cover"
          />
        ) : (
          <div className="flex h-full w-full flex-col items-center justify-center gap-2">
            <Mark variant="mono" decorative className="size-10 text-ink/20" />
            <span className="font-mono text-caption uppercase text-ink">Photos soon</span>
          </div>
        )}
        <span className="absolute left-3 top-3 inline-flex">
          <Tag className="bg-paper/95">{tag}</Tag>
        </span>
      </div>

      <div className="flex flex-1 flex-col gap-3 p-5 md:p-6">
        <h3 className="m-0 font-sans text-subheading-lg font-book uppercase leading-[1.2] text-ink">
          {item.title}
        </h3>
        <p className="m-0 font-sans text-body text-slate">{item.summary}</p>
        <p className="m-0 font-mono text-body-sm text-ink">{item.priceLabel}</p>
        <div className="mt-auto pt-2">
          <ButtonLink as={Link} prefetch={false} href={item.href} variant="ghost" size="sm">
            {askLabel}
            <span className="sr-only"> {item.title}</span>
          </ButtonLink>
        </div>
      </div>
    </article>
  );
}
