import type { Metadata } from "next";
import { headers } from "next/headers";
import { redirect } from "next/navigation";

import { OnboardingRunner } from "@/features/shell";
import { auth } from "@/lib/auth";

export const metadata: Metadata = { title: "Join the team" };

export default async function OnboardingPage({
  searchParams,
}: {
  searchParams: Promise<{ next?: string | string[] }>;
}) {
  const raw = (await searchParams).next;
  const next = Array.isArray(raw) ? raw[0] : raw;
  if (!(await auth.api.getSession({ headers: await headers() }))) redirect("/sign-in");

  return (
    <div className="min-h-dvh p-3 md:p-6">
      <main id="main" className="mx-auto mt-[12vh] w-full max-w-[560px]">
        <div className="rounded-card bg-paper p-6 md:p-8">
          <OnboardingRunner next={next} />
        </div>
      </main>
    </div>
  );
}
