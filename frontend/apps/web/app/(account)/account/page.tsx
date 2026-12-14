import type { Metadata } from "next";
import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { createSessionAccess, listOwnSessions } from "@parbe/auth";
import { Card, DisplayHeading, MonoLabel, Tag } from "@parbe/ui";

import { AccountNameForm, SessionsCard, SignOutButton } from "../../../features/account";
import { auth } from "../../../lib/auth";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Your account — Parbe",
  robots: { index: false, follow: false },
};

export default async function AccountPage() {
  const requestHeaders = await headers();
  const session = await auth.api.getSession({ headers: requestHeaders });
  if (!session) redirect("/sign-in?next=/account");
  const sessions = await listOwnSessions(createSessionAccess(auth, requestHeaders));

  return (
    <div className="mx-auto flex w-full max-w-[720px] flex-col gap-4 px-4 py-10 md:px-6 md:py-16">
      <header className="mb-2 flex flex-col gap-3">
        <MonoLabel>Account</MonoLabel>
        <DisplayHeading as="h1" size="md">
          Your account
        </DisplayHeading>
        <p className="m-0 font-sans text-body-sm text-slate">
          Your profile, the browsers signed in to your account, and sign-out.
        </p>
      </header>

      <Card className="flex flex-col gap-5">
        <h2 className="m-0 font-sans text-subheading font-medium text-ink">Profile</h2>
        <AccountNameForm name={session.user.name} />
      </Card>

      <Card className="flex flex-col gap-5">
        <h2 className="m-0 font-sans text-subheading font-medium text-ink">Email</h2>
        <dl className="m-0 grid gap-5">
          <div className="flex flex-col gap-1">
            <dt>
              <MonoLabel>Address</MonoLabel>
            </dt>
            <dd className="m-0 flex flex-wrap items-center gap-3">
              <span className="font-sans text-body text-ink">{session.user.email}</span>
              <Tag>{session.user.emailVerified ? "Verified" : "Not verified"}</Tag>
            </dd>
          </div>
        </dl>
      </Card>

      <SessionsCard result={sessions} />

      <Card className="flex flex-col gap-4">
        <h2 className="m-0 font-sans text-subheading font-medium text-ink">Signing out</h2>
        <p className="m-0 font-sans text-body-sm text-slate">
          Signing out ends the session in this browser.
        </p>
        <SignOutButton />
      </Card>
    </div>
  );
}
