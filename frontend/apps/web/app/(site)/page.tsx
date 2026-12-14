import type { Metadata } from "next";
import Link from "next/link";

import { ButtonLink, Card, DisplayHeading, MonoLabel } from "@parbe/ui";

export const metadata: Metadata = {
  alternates: { canonical: "/" },
};

const PILLARS = [
  {
    title: "Identity",
    body: "Email sign-in with verified addresses, signed JWTs (EdDSA) and a same-origin auth proxy.",
  },
  {
    title: "Organizations",
    body: "Membership in many organizations, with owner, admin and member roles checked on every request.",
  },
  {
    title: "Invitations",
    body: "Invite by email. A pending invitation joins the account at sign-in once the email is verified.",
  },
  {
    title: "Audit trail",
    body: "Each write is recorded in the same transaction as the change, with secrets redacted.",
  },
] as const;

export default function HomePage() {
  return (
    <div className="mx-auto flex w-full max-w-[calc(var(--container-page)+3rem)] flex-col gap-16 px-4 py-16 md:px-6 md:py-24">
      <section className="flex max-w-3xl flex-col gap-6">
        <MonoLabel>Parbe / Platform foundation</MonoLabel>
        <DisplayHeading as="h1" size="lg">
          Build production platforms on a foundation that is already in place.
        </DisplayHeading>
        <p className="m-0 max-w-prose font-sans text-subheading-lg text-slate">
          Authentication, organizations, roles and an audit trail are wired end to end across a Rust
          API and a Next.js front end, so your team starts with the product.
        </p>
        <div className="flex flex-wrap gap-3">
          <ButtonLink as={Link} href="/sign-up">
            Create an account
          </ButtonLink>
          <ButtonLink as={Link} href="/sign-in" variant="ghost">
            Sign in
          </ButtonLink>
        </div>
      </section>

      <section aria-label="What is included" className="grid gap-6 md:grid-cols-2 xl:grid-cols-4">
        {PILLARS.map((pillar) => (
          <Card key={pillar.title} size="sm" className="flex flex-col gap-3">
            <h2 className="m-0 font-sans text-subheading font-medium text-ink">{pillar.title}</h2>
            <p className="m-0 font-sans text-body-sm text-slate">{pillar.body}</p>
          </Card>
        ))}
      </section>
    </div>
  );
}
