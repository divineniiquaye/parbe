import type { Metadata } from "next";
import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { isStaffMember } from "../../../features/account/staff";
import { AuthIntro, authPath, InlineLink, SignInForm } from "../../../features/auth";
import { getAuthCapabilities } from "../../../features/auth/capabilities";
import { homeFor, requestedPath, SIGN_IN_ROUTE } from "../../../features/auth/next-path";
import { auth } from "../../../lib/auth";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Sign in — Ebaar Homes",
  robots: { index: false, follow: false },
};

export default async function SignInPage({
  searchParams,
}: {
  searchParams: Promise<{ email?: string | string[]; next?: string | string[] }>;
}) {
  const query = await searchParams;
  const requested = requestedPath(query.next);
  if (await auth.api.getSession({ headers: await headers() })) {
    redirect(requested ?? homeFor(await isStaffMember()));
  }

  const capabilities = await getAuthCapabilities();
  const rawEmail = Array.isArray(query.email) ? query.email[0] : query.email;
  const initialEmail = rawEmail?.trim().toLowerCase().slice(0, 254) ?? "";

  return (
    <>
      <AuthIntro step="01 / Account" title="Sign in">
        One account for guests and staff. Sign in to request a stay and see your bookings.
      </AuthIntro>
      <SignInForm
        capabilities={capabilities}
        next={requested ?? SIGN_IN_ROUTE}
        initialEmail={initialEmail}
      />
      <p className="m-0 mt-6 border-t border-mortar pt-4 font-sans text-body-sm text-slate">
        New here?{" "}
        <InlineLink
          href={authPath("/sign-up", { next: requested ?? undefined })}
          className="text-body-sm"
        >
          Create an account
        </InlineLink>
      </p>
    </>
  );
}
