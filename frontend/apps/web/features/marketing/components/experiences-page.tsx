import Link from "next/link";

import { ButtonLink, Card, DisplayHeading, EmptyState } from "@superhost/ui";
import type { PublicExperience } from "@superhost/validation";

import { experiencesPage } from "../content";
import { EXPERIENCE_EMPTY_LABEL, EXPERIENCE_ENQUIRY_HREF, experienceCards } from "../experiences";
import { ExperienceCarousel } from "./experience-carousel";
import { PageHero } from "./page-hero";

const c = experiencesPage;

const CONTACT_ACTION = (
  <ButtonLink as={Link} prefetch={false} href={EXPERIENCE_ENQUIRY_HREF} variant="ghost" size="sm">
    Contact us
  </ButtonLink>
);

export function ExperiencesPage({ experiences }: { experiences: readonly PublicExperience[] }) {
  const cards = experienceCards(experiences);

  return (
    <>
      <PageHero label={c.hero.label} title={c.hero.title} intro={c.hero.intro} />

      <section
        aria-labelledby="experiences-featured"
        className="my-20 overflow-x-clip bg-sand [contain:layout]"
      >
        <div className="mx-auto max-w-[calc(var(--container-page)+3rem)] px-4 py-20 md:px-6">
          {cards.length === 0 ? (
            <div className="flex flex-col gap-6">
              <div className="flex max-w-[46rem] flex-col gap-3">
                <h2
                  id="experiences-featured"
                  className="m-0 font-mono text-caption uppercase tracking-[0.08em] text-slate"
                >
                  {c.featured.label}
                </h2>
                <p className="m-0 font-sans text-subheading text-slate">{c.featured.intro}</p>
              </div>
              <EmptyState label={EXPERIENCE_EMPTY_LABEL} action={CONTACT_ACTION}>
                Our experiences and services are being prepared. Check back soon, or contact us.
              </EmptyState>
            </div>
          ) : (
            <ExperienceCarousel
              headingId="experiences-featured"
              items={cards}
              labels={c.featured}
            />
          )}
        </div>
      </section>

      <section
        aria-labelledby="experiences-plan"
        className="mx-auto grid max-w-[calc(var(--container-page)+3rem)] gap-10 px-4 pb-20 md:px-6 lg:grid-cols-[minmax(0,1.05fr)_minmax(0,0.95fr)] lg:items-center lg:gap-16"
      >
        <div className="flex flex-col items-start gap-6">
          <p className="m-0 font-mono text-caption uppercase tracking-[0.08em] text-slate">
            {c.plan.label}
          </p>
          <DisplayHeading as="h2" id="experiences-plan" size="lg" className="text-balance">
            {c.plan.title}
          </DisplayHeading>
          <p className="m-0 max-w-[54ch] font-sans text-subheading-lg text-slate">{c.plan.body}</p>
          <ButtonLink as={Link} prefetch={false} href={c.plan.cta.href}>
            {c.plan.cta.label}
          </ButtonLink>
        </div>

        <Card className="flex flex-col gap-0 border-taupe/40 bg-ink p-6 text-paper md:p-10">
          <p className="m-0 font-mono text-caption uppercase tracking-[0.08em] text-sand">
            HOW IT WORKS
          </p>
          <ol className="m-0 mt-6 flex list-none flex-col p-0">
            {c.plan.steps.map((step, index) => (
              <li
                key={step.n}
                className={
                  index === 0
                    ? "flex items-start gap-5"
                    : "mt-6 flex items-start gap-5 border-t border-taupe/30 pt-6"
                }
              >
                <span
                  aria-hidden="true"
                  className="font-display text-[clamp(48px,6vw,72px)] leading-[0.85] tracking-[-0.03em] text-terracotta"
                >
                  {step.n}
                </span>
                <p className="m-0 max-w-[34ch] font-sans text-body text-paper">{step.body}</p>
              </li>
            ))}
          </ol>
        </Card>
      </section>
    </>
  );
}
