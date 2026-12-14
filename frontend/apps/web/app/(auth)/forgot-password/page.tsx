import type { Metadata } from "next";

import {
  AuthIntro,
  authPath,
  ForgotPasswordForm,
  InlineLink,
  safeNextPath,
} from "../../../features/auth";
import { getAuthCapabilities } from "../../../features/auth/capabilities";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Reset your password — Ebaar Homes",
  robots: { index: false, follow: false },
};

export default async function ForgotPasswordPage({
  searchParams,
}: {
  searchParams: Promise<{ next?: string | string[]; email?: string | string[] }>;
}) {
  const query = await searchParams;
  const next = safeNextPath(query.next);
  const rawEmail = Array.isArray(query.email) ? query.email[0] : query.email;
  const initialEmail = rawEmail?.trim().toLowerCase().slice(0, 254) ?? "";
  const capabilities = await getAuthCapabilities();

  return (
    <>
      <AuthIntro step="03 / Password" title="Reset your password">
        We email a six-digit code. Enter it with a new password and you can sign in again.
      </AuthIntro>
      <ForgotPasswordForm
        next={next}
        emailCodes={capabilities.emailCodes}
        initialEmail={initialEmail}
      />
      <p className="m-0 mt-6 border-t border-mortar pt-4 font-sans text-body-sm text-slate">
        Remembered it?{" "}
        <InlineLink href={authPath("/sign-in", { next })} className="text-body-sm">
          Sign in
        </InlineLink>
      </p>
    </>
  );
}
