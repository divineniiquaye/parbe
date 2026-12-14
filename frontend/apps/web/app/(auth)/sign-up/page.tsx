import type { Metadata } from "next";
import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { DisplayHeading, MonoLabel } from "@parbe/ui";

import { SignUpForm } from "../../../features/auth";
import { auth } from "../../../lib/auth";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Create account — Parbe",
  robots: { index: false, follow: false },
};

export default async function SignUpPage({
  searchParams,
}: {
  searchParams: Promise<{ email?: string | string[] }>;
}) {
  if (await auth.api.getSession({ headers: await headers() })) redirect("/account");

  const raw = (await searchParams).email;
  const candidate = Array.isArray(raw) ? raw[0] : raw;
  const email = candidate?.trim().toLowerCase().slice(0, 254) ?? "";

  return (
    <>
      <MonoLabel>Account</MonoLabel>
      <DisplayHeading as="h1" size="md" className="mt-3 mb-3">
        Create account
      </DisplayHeading>
      <p className="m-0 mb-8 font-sans text-body-sm text-slate">
        We send a six-digit code to verify your email before the account is ready.
      </p>
      <SignUpForm initialEmail={email} />
    </>
  );
}
