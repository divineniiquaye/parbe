import type { Metadata } from "next";
import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { DisplayHeading, MonoLabel } from "@parbe/ui";
import { email as emailSchema } from "@parbe/validation";

import { authPath, VerifyEmailForm } from "../../../features/auth";
import { safeNextPath } from "../../../features/auth/next-path";
import { auth } from "../../../lib/auth";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Check your email — Parbe",
  robots: { index: false, follow: false },
};

export default async function VerifyPage({
  searchParams,
}: {
  searchParams: Promise<{ email?: string | string[]; next?: string | string[] }>;
}) {
  const query = await searchParams;
  const next = safeNextPath(query.next);
  if (await auth.api.getSession({ headers: await headers() })) redirect(next);

  const rawEmail = Array.isArray(query.email) ? query.email[0] : query.email;
  const parsed = emailSchema.safeParse(rawEmail?.trim().toLowerCase() ?? "");
  if (!parsed.success) redirect(authPath("/sign-up", { next }));
  const email = parsed.data;

  return (
    <>
      <MonoLabel>Verify</MonoLabel>
      <DisplayHeading as="h1" size="md" className="mt-3 mb-3">
        Check your email
      </DisplayHeading>
      <p className="m-0 mb-8 font-sans text-body-sm text-slate">
        Enter the six-digit code sent to {email} to finish signing in. If you did not ask for a
        code, you can ignore this page.
      </p>
      <VerifyEmailForm email={email} next={next} />
    </>
  );
}
