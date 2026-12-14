import type { Metadata } from "next";
import { headers } from "next/headers";
import Link from "next/link";

import { createSessionAccess, listOwnSessions } from "@superhost/auth";
import { ButtonLink, Card, DisplayHeading, MonoLabel, Tag } from "@superhost/ui";
import type { GuestMe, Me } from "@superhost/validation";

import {
  AccountNameForm,
  DeviceCodeCard,
  PhoneContact,
  SessionsCard,
  SignOutButton,
} from "../../../features/account";
import { guestApi } from "../../../lib/api";
import { auth } from "../../../lib/auth";
import { adminUrl } from "../../../lib/env";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Your account — Ebaar Homes",
  robots: { index: false, follow: false },
};

export default async function AccountPage() {
  const requestHeaders = await headers();
  const [me, staff, sessions, session] = await Promise.all([
    guestApi<GuestMe>("/v1/guest/me"),
    guestApi<Me>("/v1/me"),
    listOwnSessions(createSessionAccess(auth, requestHeaders)),
    auth.api.getSession({ headers: requestHeaders }),
  ]);

  return (
    <div className="mx-auto flex w-full max-w-[720px] flex-col gap-4 px-4 py-10 md:px-6 md:py-16">
      <header className="mb-2 flex flex-col gap-3">
        <MonoLabel>04 / Account</MonoLabel>
        <DisplayHeading as="h1" size="md">
          Your account
        </DisplayHeading>
        <p className="m-0 font-sans text-body-sm text-slate">
          The name we use when we write to you, and the contacts we have checked.
        </p>
      </header>

      <Card className="flex flex-col gap-5">
        <h2 className="m-0 font-sans text-subheading font-medium text-ink">Your name</h2>
        <AccountNameForm name={me.name} />
      </Card>

      <Card className="flex flex-col gap-5">
        <h2 className="m-0 font-sans text-subheading font-medium text-ink">Contacts</h2>
        <dl className="m-0 grid gap-5">
          <div className="flex flex-col gap-1">
            <dt>
              <MonoLabel>Email</MonoLabel>
            </dt>
            <dd className="m-0 flex flex-wrap items-center gap-3">
              {me.email ? (
                <span className="font-sans text-body text-ink">{me.email}</span>
              ) : (
                <span className="font-sans text-body text-slate">None</span>
              )}
              {me.email ? (
                <Tag className={me.emailVerified ? undefined : "bg-mist text-slate"}>
                  {me.emailVerified ? "Verified" : "Not verified"}
                </Tag>
              ) : null}
            </dd>
          </div>

          <PhoneContact phone={me.phone} verified={me.phoneVerified} />
        </dl>
        <p className="m-0 font-sans text-body-sm text-slate">
          Your email and phone are checked by us before they change. Ask us if one is wrong.
        </p>
      </Card>

      {staff.isStaff ? (
        <Card className="flex flex-col gap-4">
          <h2 className="m-0 font-sans text-subheading font-medium text-ink">Staff portal</h2>
          <p className="m-0 max-w-[56ch] font-sans text-body-sm text-slate">
            You are signed in as staff at {staff.memberships[0]?.orgName ?? "Ebaar Homes"}. The
            staff portal has the calendar, reservations, cleaning, maintenance and the contact
            inbox.
          </p>
          <div>
            <ButtonLink as={Link} href={`${adminUrl}/dashboard`}>
              Open the staff portal
            </ButtonLink>
          </div>
        </Card>
      ) : null}

      <DeviceCodeCard enabled={session?.user.newDeviceCode === true} />

      <SessionsCard result={sessions} />

      <Card className="flex flex-col gap-4">
        <h2 className="m-0 font-sans text-subheading font-medium text-ink">Signing out</h2>
        <p className="m-0 font-sans text-body-sm text-slate">
          Signing out ends the session here and in the staff portal on this browser.
        </p>
        <SignOutButton />
      </Card>
    </div>
  );
}
