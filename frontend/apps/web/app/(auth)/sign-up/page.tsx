import type { Metadata } from "next";
import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { AuthIntro, authPath, InlineLink, safeNextPath, SignUpForm } from "../../../features/auth";
import { getAuthCapabilities } from "../../../features/auth/capabilities";
import { auth } from "../../../lib/auth";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Create your account — Ebaar Homes",
  robots: { index: false, follow: false },
};

export default async function SignUpPage({
  searchParams,
}: {
  searchParams: Promise<{ email?: string | string[]; next?: string | string[] }>;
}) {
  const query = await searchParams;
  const next = safeNextPath(query.next);
  if (await auth.api.getSession({ headers: await headers() })) redirect(next);

  const capabilities = await getAuthCapabilities();
  const rawEmail = Array.isArray(query.email) ? query.email[0] : query.email;
  const initialEmail = rawEmail?.trim().toLowerCase().slice(0, 254) ?? "";

  return (
    <>
      <AuthIntro step="01 / Account" title="Create your account">
        A name, an email address or a Ghana mobile number. We send one code to check it.
      </AuthIntro>
      <SignUpForm capabilities={capabilities} next={next} initialEmail={initialEmail} />
      <p className="m-0 mt-6 border-t border-mortar pt-4 font-sans text-body-sm text-slate">
        Already have an account?{" "}
        <InlineLink href={authPath("/sign-in", { next })} className="text-body-sm">
          Sign in
        </InlineLink>
      </p>
    </>
  );
}
