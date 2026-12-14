import type { Metadata } from "next";

import {
  createExperienceAction,
  type Experience,
  ExperienceDialog,
  updateExperienceAction,
} from "@/features/experiences";
import { listExperiences } from "@/features/experiences/server";
import { ForbiddenState, PageHeader } from "@/features/shell";
import { bindFirst } from "@/lib/bind";
import { formatInstant } from "@/lib/dates";
import { formatMoney } from "@/lib/money";
import { getOrg, getOrgContext } from "@/lib/org";
import { canManage } from "@/lib/roles";
import { cn, EmptyState, Table, Tag, TCell, THead, TRow } from "@superhost/ui";

export const metadata: Metadata = { title: "Experiences" };

function createExperienceButton(defaultCurrency: string) {
  return (
    <ExperienceDialog
      mode="create"
      defaultCurrency={defaultCurrency}
      action={createExperienceAction}
      trigger="New experience"
    />
  );
}

function StatusPill({ active }: { active: boolean }) {
  return (
    <Tag className={cn(active ? "bg-sandy text-ink" : "bg-mist text-slate")}>
      {active ? "Active" : "Inactive"}
    </Tag>
  );
}

function ExperienceRow({
  experience,
  defaultCurrency,
  timeZone,
}: {
  experience: Experience;
  defaultCurrency: string;
  timeZone: string;
}) {
  const action = bindFirst(updateExperienceAction, experience.id);
  return (
    <TRow>
      <TCell label="Title" className="xl:w-full">
        <ExperienceDialog
          mode="edit"
          experience={experience}
          defaultCurrency={defaultCurrency}
          action={action}
          trigger={experience.title}
          triggerClassName="block min-h-11 py-2 text-left font-medium text-ink underline-offset-4 hover:underline"
        />
      </TCell>
      <TCell label="Price" className="font-mono xl:w-[1%] xl:whitespace-nowrap">
        {experience.priceMinor !== null ? (
          formatMoney(experience.priceMinor, experience.currency)
        ) : (
          <span className="uppercase text-slate">PRICE ON REQUEST</span>
        )}
      </TCell>
      <TCell label="Currency" className="font-mono xl:w-[1%] xl:whitespace-nowrap">
        {experience.currency}
      </TCell>
      <TCell label="Status" className="xl:w-[1%] xl:whitespace-nowrap">
        <StatusPill active={experience.active} />
      </TCell>
      <TCell label="Position" className="font-mono xl:w-[1%] xl:whitespace-nowrap">
        {experience.position}
      </TCell>
      <TCell label="Updated" className="font-mono xl:w-[1%] xl:whitespace-nowrap">
        {formatInstant(experience.updatedAt, timeZone)}
      </TCell>
    </TRow>
  );
}

export default async function ExperiencesPage() {
  const context = await getOrgContext();
  if (!canManage(context.role)) {
    return (
      <>
        <PageHeader title="Experiences" />
        <ForbiddenState what="experiences" />
      </>
    );
  }

  const [org, experiences] = await Promise.all([getOrg(), listExperiences()]);

  return (
    <>
      <PageHeader title="Experiences" actions={createExperienceButton(org.defaultCurrency)} />

      {experiences.length === 0 ? (
        <EmptyState label="No experiences" action={null}>
          Experiences are optional extras a guest can add to a booking request. Add one, and it
          appears on the website while it is active.
        </EmptyState>
      ) : (
        <Table label="Experiences">
          <THead>
            <TRow>
              <TCell header className="xl:w-full">
                Title
              </TCell>
              <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                Price
              </TCell>
              <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                Currency
              </TCell>
              <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                Status
              </TCell>
              <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                Position
              </TCell>
              <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                Updated
              </TCell>
            </TRow>
          </THead>
          <tbody>
            {experiences.map((experience) => (
              <ExperienceRow
                key={`${experience.id}-${experience.updatedAt}`}
                experience={experience}
                defaultCurrency={org.defaultCurrency}
                timeZone={org.timezone}
              />
            ))}
          </tbody>
        </Table>
      )}
    </>
  );
}
