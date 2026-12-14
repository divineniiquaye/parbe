import { MonoLabel } from "@superhost/ui";

import { how } from "../content";
import { Reveal } from "./reveal";
import { SectionIntro } from "./section-intro";

export function HowItWorks() {
  return (
    <section
      id="how"
      aria-labelledby="how-title"
      className="mx-auto max-w-[calc(var(--container-page)+3rem)] px-4 pb-20 md:px-6"
    >
      <SectionIntro label={how.label} title={how.title} id="how-title" />
      <ol className="m-0 mt-10 grid list-none gap-10 p-0 md:grid-cols-3">
        {how.steps.map((step) => (
          <li key={step.n} className="flex">
            <Reveal className="w-full">
              <div className="flex h-full flex-col gap-4 border-t-[1.5px] border-ink pt-5">
                <span
                  aria-hidden="true"
                  className="font-display text-[clamp(64px,10vw,128px)] leading-[0.9] tracking-[-0.03em] text-ink"
                >
                  {step.n}
                </span>
                <MonoLabel>STEP {step.n} / 3</MonoLabel>
                <h3 className="m-0 font-sans text-subheading-lg font-book uppercase leading-[1.2] text-ink">
                  {step.title}
                </h3>
                <p className="m-0 max-w-[40ch] font-sans text-body text-slate">{step.body}</p>
              </div>
            </Reveal>
          </li>
        ))}
      </ol>
    </section>
  );
}
