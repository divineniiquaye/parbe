import "server-only";
import { cookies } from "next/headers";
import { redirect } from "next/navigation";
import { cache } from "react";

import { activeMembership } from "@/lib/active-org";
import { api, type ApiOptions } from "@/lib/api";
import {
  ONBOARDING_GUARD_COOKIE,
  ONBOARDING_GUARD_SECONDS,
  staffAccessPath,
} from "@/lib/staff-access";
import type { Me, MemberRole, Org } from "@superhost/validation";

/*
 * Active organization. The cookie `sh_org` (httpOnly) names it; every org route sends it as
 * X-Org-Id. The API checks membership on every request, so a stale or forged cookie gets a 403,
 * never another org's data. Layouts cannot write cookies, so an invalid cookie falls back to the
 * same org onboarding would pick (activeMembership) for that request, and the org switcher rewrites
 * the cookie.
 */

export const ORG_COOKIE = "sh_org";

export const getMe = cache(() => api<Me>("/v1/me"));

export interface OrgContext {
  me: Me;
  orgId: string;
  role: MemberRole;
  isPersonal: boolean;
}

export async function membershiplessPath(me: Me) {
  return staffAccessPath(me, (await cookies()).get(ONBOARDING_GUARD_COOKIE)?.value);
}

export const getOrgContext = cache(async (): Promise<OrgContext> => {
  const me = await getMe();
  if (me.memberships.length === 0) redirect(await membershiplessPath(me));

  const cookieOrgId = (await cookies()).get(ORG_COOKIE)?.value;
  const membership = activeMembership(me.memberships, cookieOrgId);
  if (!membership) redirect("/onboarding");

  return {
    me,
    orgId: membership.orgId,
    role: membership.role,
    isPersonal: membership.isPersonal,
  };
});

export const getOrg = cache(() => orgApi<Org>("/v1/org"));

export async function orgApi<T>(path: string, options: Omit<ApiOptions, "orgId"> = {}): Promise<T> {
  const context = await getOrgContext();
  return api<T>(path, { ...options, orgId: context.orgId });
}

export async function setActiveOrgCookie(orgId: string): Promise<void> {
  (await cookies()).set(ORG_COOKIE, orgId, {
    httpOnly: true,
    sameSite: "lax",
    secure: process.env.NODE_ENV === "production",
    path: "/",
    maxAge: 60 * 60 * 24 * 365,
  });
}

export async function setOnboardingGuardCookie(userId: string): Promise<void> {
  (await cookies()).set(ONBOARDING_GUARD_COOKIE, userId, {
    httpOnly: true,
    sameSite: "lax",
    secure: process.env.NODE_ENV === "production",
    path: "/",
    maxAge: ONBOARDING_GUARD_SECONDS,
  });
}
