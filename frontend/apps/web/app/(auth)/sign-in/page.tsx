import type { Metadata } from "next";
import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { DisplayHeading, MonoLabel } from "@parbe/ui";

import { authPath, InlineLink, SignInForm } from "../../../features/auth";
import { safeNextPath } from "../../../features/auth/next-path";
import { auth } from "../../../lib/auth";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Sign in — Parbe",
  robots: { index: false, follow: false },
};

export default async function SignInPage({
  searchParams,
}: {
  searchParams: Promise<{ next?: string | string[] }>;
}) {
  const next = safeNextPath((await searchParams).next);
  if (await auth.api.getSession({ headers: await headers() })) redirect(next);

  return (
    <>
      <MonoLabel>Account</MonoLabel>
      <DisplayHeading as="h1" size="md" className="mt-3 mb-8">
        Sign in
      </DisplayHeading>
      <SignInForm next={next} />
      <p className="m-0 mt-6 border-t border-mortar pt-4 font-sans text-body-sm text-slate">
        New here?{" "}
        <InlineLink href={authPath("/sign-up", { next })} className="text-body-sm">
          Create an account
        </InlineLink>
      </p>
    </>
  );
}
