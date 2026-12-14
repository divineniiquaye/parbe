import type { ReactNode } from "react";

import { DisplayHeading, MonoLabel } from "@superhost/ui";

export interface LegalSection {
  heading: string;
  body: ReactNode;
}

export function LegalPage({
  label,
  title,
  updated,
  sections,
}: {
  label: string;
  title: string;
  updated: string;
  sections: LegalSection[];
}) {
  return (
    <div className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 py-10 md:px-6 md:py-16">
      <header className="flex max-w-[68ch] flex-col gap-3">
        <MonoLabel>{label}</MonoLabel>
        <DisplayHeading as="h1" size="lg">
          {title}
        </DisplayHeading>
        <p className="m-0 font-mono text-caption uppercase text-slate">Last updated {updated}</p>
      </header>

      <div className="mt-10 flex max-w-[68ch] flex-col gap-8">
        {sections.map((section) => (
          <section key={section.heading} className="flex min-w-0 flex-col gap-3">
            <h2 className="m-0 font-sans text-subheading-lg font-medium text-ink">
              {section.heading}
            </h2>
            <div className="flex min-w-0 flex-col gap-3 font-sans text-body leading-[1.5] text-slate [&_a]:text-clay [&_a]:underline [&_a]:underline-offset-4 [&_li]:pl-1 [&_ul]:m-0 [&_ul]:flex [&_ul]:list-disc [&_ul]:flex-col [&_ul]:gap-2 [&_ul]:pl-5">
              {section.body}
            </div>
          </section>
        ))}
      </div>
    </div>
  );
}
