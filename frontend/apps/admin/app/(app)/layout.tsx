import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { AppShell, navFor } from "@/features/shell";
import { auth } from "@/lib/auth";
import { getOrgContext } from "@/lib/org";

type Membership = Awaited<ReturnType<typeof getOrgContext>>["me"]["memberships"][number];

function activeOrgName(memberships: Membership[], orgId: string): string {
  return memberships.find((membership) => membership.orgId === orgId)?.orgName ?? "";
}

function shellUser(user: { name: string; email: string }) {
  return { name: user.name, email: user.email };
}

export default async function AppLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  const session = await auth.api.getSession({ headers: await headers() });
  if (!session) redirect("/sign-in");

  const context = await getOrgContext();

  return (
    <AppShell
      nav={navFor(context.role)}
      orgName={activeOrgName(context.me.memberships, context.orgId)}
      user={shellUser(session.user)}
    >
      {children}
    </AppShell>
  );
}
