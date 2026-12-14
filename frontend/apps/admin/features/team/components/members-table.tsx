import { formatDate } from "@/lib/dates";
import { MonoLabel, StatusPill, Table, TCell, THead, TRow } from "@superhost/ui";
import type { Member } from "@superhost/validation";

import { RemoveMemberDialog } from "./remove-member-dialog";
import { RoleMenu } from "./role-menu";

export function MembersTable({
  members,
  viewerUserId,
  canEditTeam,
  owner,
}: {
  members: Member[];
  viewerUserId: string;
  canEditTeam: boolean;
  owner: boolean;
}) {
  return (
    <Table label="Team members">
      <THead>
        <TRow>
          <TCell header className="xl:w-full">
            Member
          </TCell>
          <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
            Role
          </TCell>
          <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
            Joined
          </TCell>
          <TCell header>{canEditTeam ? "Actions" : ""}</TCell>
        </TRow>
      </THead>
      <tbody>
        {members.map((member) => {
          const self = member.userId === viewerUserId;
          return (
            <TRow key={member.id}>
              <TCell label="Member" className="xl:w-full">
                <span className="block font-medium text-ink">{member.name}</span>
                <MonoLabel>{member.email}</MonoLabel>
              </TCell>
              <TCell label="Role" className="xl:w-[1%] xl:whitespace-nowrap">
                <StatusPill domain="member.role" status={member.role} />
              </TCell>
              <TCell label="Joined" className="xl:w-[1%] xl:whitespace-nowrap font-mono">
                {formatDate(member.createdAt.slice(0, 10))}
              </TCell>
              <TCell label="Actions" className="xl:whitespace-nowrap">
                {self ? (
                  <MonoLabel>You</MonoLabel>
                ) : canEditTeam && canChangeMember(owner, member.role) ? (
                  <div className="flex flex-wrap gap-2">
                    <RoleMenu
                      memberId={member.id}
                      name={member.name}
                      role={member.role}
                      canGrantElevated={owner}
                    />
                    <RemoveMemberDialog memberId={member.id} name={member.name} />
                  </div>
                ) : null}
              </TCell>
            </TRow>
          );
        })}
      </tbody>
    </Table>
  );
}

function canChangeMember(owner: boolean, role: Member["role"]): boolean {
  return owner || (role !== "owner" && role !== "admin");
}
