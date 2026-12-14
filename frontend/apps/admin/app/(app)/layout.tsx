import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { ContactPrompt } from "@/features/settings";
import { AppShell, navFor } from "@/features/shell";
import { auth } from "@/lib/auth";
import { getOrgContext } from "@/lib/org";
import { isPlaceholderEmail } from "@superhost/auth";

type Membership = Awaited<ReturnType<typeof getOrgContext>>["me"]["memberships"][number];

function activeOrgName(memberships: Membership[], orgId: string): string {
  return memberships.find((membership) => membership.orgId === orgId)?.orgName ?? "";
}

function toShellUser(user: { name: string; email: string; phoneNumber?: string | null }) {
  return {
    name: user.name,
    email: isPlaceholderEmail(user.email) ? "" : user.email,
    phone: user.phoneNumber ?? "",
  };
}

export default async function AppLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  const session = await auth.api.getSession({ headers: await headers() });
  if (!session) redirect("/sign-in");

  const context = await getOrgContext();
  const needsEmail = isPlaceholderEmail(session.user.email) || session.user.emailVerified !== true;
  const needsPhone = !session.user.phoneNumber || session.user.phoneNumberVerified !== true;

  return (
    <AppShell
      nav={navFor(context.role)}
      orgName={activeOrgName(context.me.memberships, context.orgId)}
      user={toShellUser(session.user)}
    >
      {needsEmail || needsPhone ? (
        <ContactPrompt needsEmail={needsEmail} needsPhone={needsPhone} />
      ) : null}
      {children}
    </AppShell>
  );
}
