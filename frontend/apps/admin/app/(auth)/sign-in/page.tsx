import type { Metadata } from "next";
import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { SignInForm } from "@/features/auth";
import { auth } from "@/lib/auth";
import { safeAdminNext } from "@/lib/next-path";
import { DisplayHeading, MonoLabel } from "@superhost/ui";

export const metadata: Metadata = { title: "Sign in" };

export default async function SignInPage({
  searchParams,
}: {
  searchParams: Promise<{ next?: string | string[] }>;
}) {
  const raw = (await searchParams).next;
  const next = safeAdminNext(Array.isArray(raw) ? raw[0] : raw);
  if (await auth.api.getSession({ headers: await headers() })) redirect(next);

  return (
    <>
      <MonoLabel>01 / Account</MonoLabel>
      <DisplayHeading as="h1" size="md" className="mt-3 mb-8">
        Sign in
      </DisplayHeading>
      <SignInForm next={next} />
    </>
  );
}
