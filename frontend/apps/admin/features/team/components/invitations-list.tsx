import { formatDate } from "@/lib/dates";
import { EmptyState, MonoLabel, StatusPill } from "@superhost/ui";
import { formatPhone, type Invitation } from "@superhost/validation";

import { ResendInvitationButton } from "./resend-invitation-button";
import { RevokeInvitationButton } from "./revoke-invitation-button";

export function InvitationsList({ invitations }: { invitations: Invitation[] }) {
  if (invitations.length === 0) {
    return (
      <EmptyState label="No invitations" action={null}>
        Nobody is waiting to join. Use the invite form to add a teammate.
      </EmptyState>
    );
  }
  return (
    <ul className="m-0 flex list-none flex-col p-0">
      {invitations.map((invitation) => {
        const contact = invitation.email ?? (invitation.phone ? formatPhone(invitation.phone) : "");
        const channel = invitation.email ? "email" : "sms";
        return (
          <li
            key={invitation.id}
            className="flex flex-wrap items-center justify-between gap-3 border-t border-mortar py-3 first:border-t-0 first:pt-0"
          >
            <div className="flex min-w-0 flex-col gap-1">
              <span className="truncate font-sans text-body font-medium text-ink">{contact}</span>
              <MonoLabel>
                {channel === "sms" ? "SMS" : "Email"} · Invited by {invitation.invitedBy.name} ·{" "}
                {formatDate(invitation.createdAt.slice(0, 10))}
              </MonoLabel>
            </div>
            <div className="flex flex-wrap items-center gap-3">
              <StatusPill domain="member.role" status={invitation.role} />
              <ResendInvitationButton
                invitationId={invitation.id}
                contact={contact}
                channel={channel}
              />
              <RevokeInvitationButton invitationId={invitation.id} contact={contact} />
            </div>
          </li>
        );
      })}
    </ul>
  );
}
