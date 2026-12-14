import { z } from "zod";

import { currency, email, memberRole, text, timezone } from "./common.ts";
import type { InvitationStatus, MemberRole } from "./common.ts";

/* Organization, members, invitations, identity (api.md §2–§3). */

export const onboardingInput = z.strictObject({
  orgName: text(1, 120).optional(),
});

export const orgPatch = z.strictObject({
  name: text(1, 120).optional(),
  defaultCurrency: currency.optional(),
  timezone: timezone.optional(),
});

export const memberPatch = z.strictObject({
  role: memberRole,
});

export const invitationInput = z
  .strictObject({
    email: email.optional(),
    phone: z
      .string()
      .trim()
      .regex(/^\+[1-9]\d{7,14}$/, "Use an E.164 phone number, such as +233241234567.")
      .optional(),
    role: memberRole,
  })
  .refine((value) => Boolean(value.email) !== Boolean(value.phone), {
    message: "Send to an email address or a phone number, not both.",
    path: ["email"],
  });

/* ---- response types ---- */

export interface UserSummary {
  id: string;
  authUserId: string;
  email: string;
  name: string;
}

export interface Membership {
  orgId: string;
  orgName: string;
  role: MemberRole;
  isPersonal: boolean;
}

export interface Me {
  user: UserSummary;
  memberships: Membership[];
  pendingInvitations: number;
  isStaff: boolean;
}

export interface OnboardingResult extends Me {
  createdOrgId: string | null;
}

export interface Org {
  id: string;
  name: string;
  isPersonal: boolean;
  defaultCurrency: string;
  timezone: string;
  createdAt: string;
  myRole: MemberRole;
}

export interface Member {
  id: string;
  userId: string;
  email: string;
  name: string;
  role: MemberRole;
  createdAt: string;
}

export interface Invitation {
  id: string;
  email: string | null;
  phone: string | null;
  role: MemberRole;
  status: InvitationStatus;
  invitedBy: { userId: string; name: string };
  createdAt: string;
}

export type InviteResult =
  | { result: "member_added"; member: Member }
  | { result: "invited"; invitation: Invitation };

export interface AuditEntry {
  id: number;
  action: string;
  entityType: string;
  entityId: string | null;
  actor: { userId: string; name: string } | null;
  changes: { before?: Record<string, unknown> | null; after?: Record<string, unknown> | null };
  createdAt: string;
}
