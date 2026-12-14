import type { Metadata } from "next";

import { PageHeader } from "@/features/shell";
import { getOrg, getOrgContext } from "@/lib/org";
import { ROLE_LABEL } from "@/lib/roles";
import { Card, EmptyState, MonoLabel, SectionHeading } from "@parbe/ui";

export const metadata: Metadata = { title: "Dashboard" };

export default async function DashboardPage() {
  const context = await getOrgContext();
  const org = await getOrg();

  return (
    <>
      <PageHeader title="Dashboard" />

      <div className="grid gap-6 md:grid-cols-2">
        <Card size="sm" className="flex flex-col gap-4">
          <MonoLabel>Organization</MonoLabel>
          <p className="m-0 font-sans text-subheading text-ink">{org.name}</p>
          <p className="m-0 font-sans text-body-sm text-slate">
            Your role: {ROLE_LABEL[context.role]}
          </p>
        </Card>

        <Card size="sm" className="flex flex-col gap-4">
          <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
            Modules
          </SectionHeading>
          <EmptyState label="No modules yet" action={null}>
            Add a feature under features/ and list it in features/shell/nav.ts to show it here.
          </EmptyState>
        </Card>
      </div>
    </>
  );
}
