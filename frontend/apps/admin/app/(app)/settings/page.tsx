import type { Metadata } from "next";
import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { OrgSettingsForm, SessionsCard } from "@/features/settings";
import { PageHeader } from "@/features/shell";
import { auth } from "@/lib/auth";
import { getOrg, getOrgContext } from "@/lib/org";
import { canManage, isOwner } from "@/lib/roles";
import { createSessionAccess, listOwnSessions } from "@parbe/auth";
import { Card, MonoLabel, SectionHeading } from "@parbe/ui";

export const metadata: Metadata = { title: "Settings" };

export default async function SettingsPage() {
  const session = await auth.api.getSession({ headers: await headers() });
  if (!session) redirect("/sign-in?next=/settings");

  const context = await getOrgContext();
  const manager = canManage(context.role);
  const org = manager ? await getOrg() : null;
  const owner = manager && isOwner(context.role);
  const sessions = await listOwnSessions(createSessionAccess(auth, await headers()));

  return (
    <>
      <PageHeader title="Settings" />
      <div className="grid gap-6">
        <div className={org ? "grid gap-6 xl:grid-cols-2 xl:items-start" : "grid gap-6"}>
          <Card size="sm" className="flex min-w-0 flex-col gap-6">
            <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
              Your account
            </SectionHeading>
            <dl className="m-0 grid gap-x-6 gap-y-5 sm:grid-cols-2">
              <ReadOnly label="Name">{session.user.name}</ReadOnly>
              <ReadOnly label="Email">{session.user.email}</ReadOnly>
            </dl>
          </Card>

          {org ? (
            <Card size="sm" className="@container flex min-w-0 flex-col gap-6">
              <div className="flex items-center justify-between gap-3">
                <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
                  Organization
                </SectionHeading>
                <MonoLabel>Organization settings</MonoLabel>
              </div>
              {owner ? (
                <OrgSettingsForm org={org} />
              ) : (
                <>
                  <dl className="m-0 grid gap-x-6 gap-y-5 sm:grid-cols-2">
                    <ReadOnly label="Organization name">{org.name}</ReadOnly>
                    <ReadOnly label="Default currency">{org.defaultCurrency}</ReadOnly>
                    <ReadOnly label="Timezone">{org.timezone}</ReadOnly>
                  </dl>
                  <p className="m-0 font-sans text-body-sm text-slate">
                    Only an owner can change these settings.
                  </p>
                </>
              )}
            </Card>
          ) : null}
        </div>

        <SessionsCard result={sessions} />
      </div>
    </>
  );
}

function ReadOnly({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <dt>
        <MonoLabel>{label}</MonoLabel>
      </dt>
      <dd className="m-0 font-sans text-body text-ink">{children}</dd>
    </div>
  );
}
