import { DisplayHeading, MonoLabel } from "@superhost/ui";

export function AuthIntro({
  step,
  title,
  children,
}: {
  step: string;
  title: string;
  children: React.ReactNode;
}) {
  return (
    <div className="mb-6 flex flex-col gap-3">
      <MonoLabel>{step}</MonoLabel>
      <DisplayHeading as="h1" size="md">
        {title}
      </DisplayHeading>
      <p className="m-0 font-sans text-body-sm text-slate">{children}</p>
    </div>
  );
}
