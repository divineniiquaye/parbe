import type { Metadata } from "next";
import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { VerifyEmailForm } from "@/features/auth";
import { auth } from "@/lib/auth";
import { safeAdminNext } from "@/lib/next-path";
import { DisplayHeading, MonoLabel } from "@superhost/ui";
import { email as emailSchema } from "@superhost/validation";

export const metadata: Metadata = { title: "Verify your email" };

export default async function VerifyPage({
  searchParams,
}: {
  searchParams: Promise<{ email?: string | string[]; next?: string | string[] }>;
}) {
  const query = await searchParams;
  const rawNext = query.next;
  const next = safeAdminNext(Array.isArray(rawNext) ? rawNext[0] : rawNext);
  if (await auth.api.getSession({ headers: await headers() })) redirect(next);

  const raw = query.email;
  const candidate = Array.isArray(raw) ? raw[0] : raw;
  const parsed = emailSchema.safeParse(candidate?.trim().toLowerCase() ?? "");
  if (!parsed.success) redirect("/sign-up");
  const email = parsed.data;

  return (
    <>
      <MonoLabel>02 / Verify</MonoLabel>
      <DisplayHeading as="h1" size="md" className="mt-3 mb-3">
        Check your email
      </DisplayHeading>
      <p className="m-0 mb-8 font-sans text-body-sm text-slate">
        Enter the six-digit code to finish creating your account.
      </p>
      <VerifyEmailForm email={email} next={next} />
    </>
  );
}
