import { Card, MonoLabel, SectionHeading } from "@superhost/ui";

import { aboutPage } from "../content";
import { CheckList } from "./check-list";
import { ClosingCta } from "./closing-cta";
import { PageHero } from "./page-hero";

const c = aboutPage;

export function AboutPage() {
  return (
    <>
      <PageHero label={c.hero.label} title={c.hero.title} intro={c.hero.intro} />

      <section aria-labelledby="about-what" className="my-20 bg-sand">
        <div className="mx-auto max-w-[calc(var(--container-page)+3rem)] px-4 py-20 md:px-6">
          <h2 id="about-what" className="m-0">
            <MonoLabel>{c.what.label}</MonoLabel>
          </h2>
          <ul className="m-0 mt-10 grid list-none gap-4 p-0 md:grid-cols-3">
            {c.what.items.map((item) => (
              <li key={item.n} className="flex">
                <Card className="flex h-full w-full flex-col gap-4">
                  <MonoLabel>{item.n}</MonoLabel>
                  <h3 className="m-0 font-sans text-subheading-lg font-book uppercase leading-[1.2] text-ink">
                    {item.title}
                  </h3>
                  <p className="m-0 font-sans text-body text-slate">{item.body}</p>
                </Card>
              </li>
            ))}
          </ul>
        </div>
      </section>

      <section
        aria-labelledby="about-how"
        className="mx-auto flex max-w-[calc(var(--container-page)+3rem)] flex-col gap-10 px-4 py-20 md:px-6"
      >
        <div className="flex flex-col items-start gap-3">
          <h2 id="about-how" className="m-0">
            <MonoLabel>{c.how.label}</MonoLabel>
          </h2>
          <SectionHeading as="h3">{c.how.title}</SectionHeading>
        </div>
        <CheckList items={c.how.items} />
      </section>

      <ClosingCta
        id="about-cta"
        title={c.cta.title}
        primary={c.cta.primary}
        secondary={c.cta.secondary}
      />
    </>
  );
}
