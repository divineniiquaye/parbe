import type { Metadata } from "next";
import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { SignUpForm } from "@/features/auth";
import { auth } from "@/lib/auth";
import { DisplayHeading, MonoLabel } from "@parbe/ui";

export const metadata: Metadata = { title: "Create account" };

export default async function SignUpPage({
  searchParams,
}: {
  searchParams: Promise<{ email?: string | string[] }>;
}) {
  if (await auth.api.getSession({ headers: await headers() })) redirect("/dashboard");

  const raw = (await searchParams).email;
  const candidate = Array.isArray(raw) ? raw[0] : raw;
  const email = candidate?.trim().toLowerCase().slice(0, 254) ?? "";

  return (
    <>
      <MonoLabel>01 / Account</MonoLabel>
      <DisplayHeading as="h1" size="md" className="mt-3 mb-3">
        Create account
      </DisplayHeading>
      <p className="m-0 mb-8 font-sans text-body-sm text-slate">
        Your account is created first. An organization invitation is applied once you verify your
        email.
      </p>
      <SignUpForm initialEmail={email} />
    </>
  );
}
