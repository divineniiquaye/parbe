import { Logo } from "@parbe/brand";
import { Card, DisplayHeading, MonoLabel } from "@parbe/ui";

const FACTS = [
  "Organizations with owner, admin and member roles",
  "Invitations join people when they sign in",
  "Every change is recorded in the audit log",
] as const;

export function AuthIntro() {
  return (
    <Card tone="ink" size="lg" className="flex w-full flex-col justify-between gap-6 md:gap-10">
      <Logo variant="lockup" tone="light" className="text-heading-sm" />
      <div className="flex flex-col gap-6">
        <MonoLabel tone="inverse">Workspace</MonoLabel>
        <DisplayHeading as="h2" size="md" className="text-paper">
          Production-ready foundations for your platform.
        </DisplayHeading>
      </div>
      <ol className="m-0 hidden list-none flex-col gap-3 p-0 md:flex">
        {FACTS.map((fact, index) => (
          <li
            key={fact}
            className="flex gap-4 border-t border-umber pt-3 font-sans text-body-sm text-mortar"
          >
            <MonoLabel tone="inverse" className="shrink-0">
              {String(index + 1).padStart(2, "0")}
            </MonoLabel>
            <span>{fact}</span>
          </li>
        ))}
      </ol>
    </Card>
  );
}
