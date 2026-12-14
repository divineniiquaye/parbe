import { z } from "zod";

import { currency, email, memberRole, text, timezone } from "./common.ts";
import type { InvitationStatus, MemberRole } from "./common.ts";

/* Organization, members, invitations and identity. */

export const orgPatch = z.strictObject({
  name: text(1, 120).optional(),
  defaultCurrency: currency.optional(),
  timezone: timezone.optional(),
});

export const memberPatch = z.strictObject({
  role: memberRole,
});

export const invitationInput = z.strictObject({
  email,
  role: memberRole,
});

/* ---- response types ---- */

export interface UserSummary {
  id: string;
  authUserId: string;
  email: string;
  name: string;
  emailVerified: boolean;
}

export interface Membership {
  orgId: string;
  orgName: string;
  role: MemberRole;
}

export interface Me {
  user: UserSummary;
  memberships: Membership[];
  pendingInvitations: number;
}

export type OnboardingResult = Me;

export interface Org {
  id: string;
  name: string;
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
  email: string;
  role: MemberRole;
  status: InvitationStatus;
  invitedByName: string;
  createdAt: string;
}

export interface AuditEntry {
  id: number;
  action: string;
  entityType: string;
  entityId: string | null;
  actor: { userId: string; name: string } | null;
  changes: { before?: Record<string, unknown> | null; after?: Record<string, unknown> | null };
  createdAt: string;
}
