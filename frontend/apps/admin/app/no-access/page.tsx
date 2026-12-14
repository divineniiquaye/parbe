import type { Metadata } from "next";
import { headers } from "next/headers";
import Link from "next/link";
import { redirect } from "next/navigation";

import { signOutAction } from "@/features/auth";
import { api } from "@/lib/api";
import { auth } from "@/lib/auth";
import { membershiplessPath } from "@/lib/org";
import { Button, ButtonLink, Card, DisplayHeading, MonoLabel } from "@parbe/ui";
import type { Me } from "@parbe/validation";

export const metadata: Metadata = { title: "No organization access" };

export default async function NoAccessPage() {
  if (!(await auth.api.getSession({ headers: await headers() }))) redirect("/sign-in");

  const me = await api<Me>("/v1/me");
  if (me.memberships.length > 0) redirect("/dashboard");
  if ((await membershiplessPath(me)) === "/onboarding") redirect("/onboarding");

  return (
    <div className="min-h-dvh p-3 md:p-6">
      <main id="main" className="mx-auto mt-[12vh] w-full max-w-[560px]">
        <Card className="flex flex-col gap-6 p-6 md:p-8">
          <MonoLabel>Workspace</MonoLabel>
          <DisplayHeading as="h1" size="md">
            No organization access
          </DisplayHeading>
          <p className="m-0 font-sans text-body text-slate">
            This account is not in an organization yet. Ask an owner to invite {me.user.email} to
            the team, then check for the invitation again.
          </p>
          <div className="flex flex-wrap gap-3">
            <ButtonLink as={Link} href="/onboarding?retry=1" variant="primary">
              Check for invitations
            </ButtonLink>
            <form action={signOutAction}>
              <Button type="submit" variant="ghost">
                Sign out
              </Button>
            </form>
          </div>
        </Card>
      </main>
    </div>
  );
}
