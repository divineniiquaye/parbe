import { Card, MonoLabel } from "@superhost/ui";

import { whyDirect } from "../content";
import { Reveal } from "./reveal";
import { SectionIntro } from "./section-intro";

export function WhyDirect() {
  return (
    <section id="why" aria-labelledby="why-title" className="my-20 bg-sand">
      <div className="mx-auto max-w-[calc(var(--container-page)+3rem)] px-4 py-20 md:px-6">
        <SectionIntro label={whyDirect.label} title={whyDirect.title} id="why-title" />
        <ul className="m-0 mt-10 grid list-none gap-4 p-0 md:grid-cols-3">
          {whyDirect.items.map((item) => (
            <li key={item.n} className="flex">
              <Reveal className="w-full">
                <Card className="flex h-full flex-col gap-4">
                  <MonoLabel>{item.n}</MonoLabel>
                  <h3 className="m-0 font-sans text-subheading-lg font-book uppercase leading-[1.2] text-ink">
                    {item.title}
                  </h3>
                  <p className="m-0 font-sans text-body text-slate">{item.body}</p>
                </Card>
              </Reveal>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
