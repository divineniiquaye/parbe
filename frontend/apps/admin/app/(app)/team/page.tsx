import type { Metadata } from "next";

import { ForbiddenState, PageHeader } from "@/features/shell";
import { InvitationsList, InviteForm, MembersTable } from "@/features/team";
import { listInvitations, listMembers } from "@/features/team/server";
import { getOrgContext } from "@/lib/org";
import { canEditTeam, canManage, isOwner } from "@/lib/roles";
import { Card, MonoLabel, SectionHeading } from "@superhost/ui";

export const metadata: Metadata = { title: "Team" };

export default async function TeamPage() {
  const context = await getOrgContext();
  if (!canManage(context.role)) {
    return (
      <>
        <PageHeader title="Team" />
        <ForbiddenState what="the team" />
      </>
    );
  }

  const owner = isOwner(context.role);
  const editTeam = canEditTeam(context.role);
  const [members, invitations] = await Promise.all([listMembers(), listInvitations()]);

  return (
    <>
      <PageHeader title="Team" />

      <div className="flex flex-col gap-6">
        <Card size="sm" className="flex flex-col gap-5">
          <div className="flex items-center justify-between gap-3">
            <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
              Members
            </SectionHeading>
            <MonoLabel>
              {members.length} {members.length === 1 ? "member" : "members"}
            </MonoLabel>
          </div>
          <MembersTable
            members={members}
            viewerUserId={context.me.user.id}
            canEditTeam={editTeam}
            owner={owner}
          />
          {!editTeam ? (
            <p className="m-0 font-sans text-body-sm text-slate">
              Only an owner or admin can change roles or remove members.
            </p>
          ) : !owner ? (
            <p className="m-0 font-sans text-body-sm text-slate">
              As an admin you can manage managers, support, cleaners and maintenance. Only an owner
              can change an owner or another admin.
            </p>
          ) : null}
        </Card>

        <div className="grid gap-6 lg:grid-cols-2">
          <Card size="sm" className="flex flex-col gap-5">
            <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
              Invite someone
            </SectionHeading>
            <p className="m-0 font-sans text-body-sm text-slate">
              A person who already has an account joins at once. Anyone else is saved as pending,
              and joins when they verify that email or phone.
            </p>
            <InviteForm canInviteElevated={owner} />
          </Card>

          <Card size="sm" className="flex flex-col gap-5">
            <div className="flex items-center justify-between gap-3">
              <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
                Pending invitations
              </SectionHeading>
              <MonoLabel>{invitations.length} waiting</MonoLabel>
            </div>
            <InvitationsList invitations={invitations} />
          </Card>
        </div>
      </div>
    </>
  );
}
