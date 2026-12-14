import { DisplayHeading, MonoLabel } from "@superhost/ui";

export function SectionIntro({ label, title, id }: { label: string; title: string; id: string }) {
  return (
    <div className="flex flex-col items-start gap-3">
      <MonoLabel>{label}</MonoLabel>
      <DisplayHeading as="h2" size="lg" id={id} className="text-balance">
        {title}
      </DisplayHeading>
    </div>
  );
}
