"use client";

import { ArrowLeft, ArrowRight } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";

import type { ExperienceCardItem } from "../experiences";
import { ExperienceCard } from "./experience-card";

export type CarouselItem = ExperienceCardItem;

export interface ExperienceCarouselLabels {
  label: string;
  intro: string;
  tag: string;
  askLabel: string;
  previous: string;
  next: string;
}

function slideLeft(track: HTMLElement, slide: HTMLElement): number {
  return slide.getBoundingClientRect().left - track.getBoundingClientRect().left + track.scrollLeft;
}

export function ExperienceCarousel({
  items,
  labels,
  headingId,
}: {
  items: readonly CarouselItem[];
  labels: ExperienceCarouselLabels;
  headingId: string;
}) {
  const trackRef = useRef<HTMLUListElement>(null);
  const frame = useRef(0);
  const [active, setActive] = useState(0);

  const indexAtScroll = useCallback((): number => {
    const track = trackRef.current;
    if (!track) return 0;
    const slides = Array.from(track.children) as HTMLElement[];
    const edge = track.scrollLeft + 12;
    let best = 0;
    slides.forEach((slide, index) => {
      if (slideLeft(track, slide) <= edge) best = index;
    });
    return best;
  }, []);

  const onScroll = useCallback(() => {
    cancelAnimationFrame(frame.current);
    frame.current = requestAnimationFrame(() => setActive(indexAtScroll()));
  }, [indexAtScroll]);

  useEffect(() => () => cancelAnimationFrame(frame.current), []);

  const goTo = useCallback((index: number) => {
    const track = trackRef.current;
    if (!track) return;
    const slides = Array.from(track.children) as HTMLElement[];
    if (slides.length === 0) return;
    const next = Math.min(Math.max(index, 0), slides.length - 1);
    const slide = slides[next];
    if (!slide) return;
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    track.scrollTo({ left: slideLeft(track, slide), behavior: reduce ? "auto" : "smooth" });
  }, []);

  const previous = useCallback(() => goTo(active - 1), [active, goTo]);
  const next = useCallback(() => goTo(active + 1), [active, goTo]);

  const total = items.length;
  const position = String(active + 1).padStart(2, "0");
  const count = String(total).padStart(2, "0");

  return (
    <div
      role="region"
      aria-roledescription="carousel"
      aria-label={labels.label}
      className="flex flex-col gap-8"
    >
      <div className="flex flex-wrap items-end justify-between gap-6">
        <div className="flex max-w-[46rem] flex-col gap-3">
          <h2
            id={headingId}
            className="m-0 font-mono text-caption uppercase tracking-[0.08em] text-slate"
          >
            {labels.label}
          </h2>
          <p className="m-0 font-sans text-subheading text-slate">{labels.intro}</p>
        </div>
        <div className="flex items-center gap-3">
          <p className="m-0 min-w-[4.5rem] text-right font-mono text-caption uppercase text-slate">
            {position} / {count}
          </p>
          <button
            type="button"
            onClick={previous}
            disabled={active === 0}
            aria-label={labels.previous}
            className="inline-flex size-11 items-center justify-center rounded-pill border-[1.5px] border-ink bg-paper text-ink transition-colors hover:bg-mist disabled:cursor-not-allowed disabled:border-taupe disabled:text-taupe focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay"
          >
            <ArrowLeft aria-hidden="true" size={20} strokeWidth={1.5} />
          </button>
          <button
            type="button"
            onClick={next}
            disabled={active === total - 1}
            aria-label={labels.next}
            className="inline-flex size-11 items-center justify-center rounded-pill border-[1.5px] border-ink bg-paper text-ink transition-colors hover:bg-mist disabled:cursor-not-allowed disabled:border-taupe disabled:text-taupe focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay"
          >
            <ArrowRight aria-hidden="true" size={20} strokeWidth={1.5} />
          </button>
        </div>
      </div>

      <ul
        ref={trackRef}
        onScroll={onScroll}
        aria-label={labels.label}
        className="m-0 flex list-none gap-4 overflow-x-auto scroll-smooth p-0 pb-1 [scrollbar-width:none] snap-x snap-mandatory motion-reduce:scroll-auto focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-clay md:gap-6 [&::-webkit-scrollbar]:hidden"
      >
        {items.map((item, index) => (
          <li
            key={item.id}
            aria-roledescription="slide"
            aria-label={`${index + 1} of ${total}`}
            className="w-[85vw] max-w-[26rem] shrink-0 snap-start md:w-[calc((100%-1.5rem)/2)] md:max-w-none xl:w-[calc((100%-3rem)/3)]"
          >
            <ExperienceCard item={item} tag={labels.tag} askLabel={labels.askLabel} />
          </li>
        ))}
      </ul>
      <p className="m-0 text-center font-mono text-caption uppercase text-slate xl:hidden">
        Swipe to see more
      </p>
    </div>
  );
}
