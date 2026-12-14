import { DisplayHeading, MonoLabel } from "@superhost/ui";

export function PageHero({ label, title, intro }: { label: string; title: string; intro: string }) {
  return (
    <header className="mx-auto flex max-w-[calc(var(--container-page)+3rem)] flex-col px-4 pt-12 md:px-6 md:pt-20">
      <div className="flex max-w-[880px] flex-col items-start gap-6">
        <MonoLabel>{label}</MonoLabel>
        <DisplayHeading as="h1" size="lg" className="text-balance">
          {title}
        </DisplayHeading>
        <p className="m-0 max-w-[62ch] font-sans text-subheading-lg text-slate">{intro}</p>
      </div>
    </header>
  );
}
