import type { Metadata } from "next";
import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { email as emailSchema } from "@superhost/validation";

import { isStaffMember } from "../../../features/account/staff";
import { AuthIntro, authPath, VerifyEmailForm } from "../../../features/auth";
import { homeFor, requestedPath, SIGN_IN_ROUTE } from "../../../features/auth/next-path";
import { auth } from "../../../lib/auth";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Check your email — Ebaar Homes",
  robots: { index: false, follow: false },
};

export default async function VerifyPage({
  searchParams,
}: {
  searchParams: Promise<{ email?: string | string[]; next?: string | string[] }>;
}) {
  const query = await searchParams;
  const requested = requestedPath(query.next);
  if (await auth.api.getSession({ headers: await headers() })) {
    redirect(requested ?? homeFor(await isStaffMember()));
  }

  const rawEmail = Array.isArray(query.email) ? query.email[0] : query.email;
  const parsed = emailSchema.safeParse(rawEmail?.trim().toLowerCase() ?? "");
  if (!parsed.success) redirect(authPath("/sign-up", { next: requested ?? undefined }));
  const email = parsed.data;

  return (
    <>
      <AuthIntro step="02 / Verify" title="Check your email">
        Enter the six-digit code sent to {email} to finish signing in. If you did not ask for a
        code, you can ignore this page.
      </AuthIntro>
      <VerifyEmailForm email={email} next={requested ?? SIGN_IN_ROUTE} />
    </>
  );
}
