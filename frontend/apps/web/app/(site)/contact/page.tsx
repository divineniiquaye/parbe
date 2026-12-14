import type { Metadata } from "next";
import { headers } from "next/headers";
import Link from "next/link";

import { isPlaceholderEmail } from "@superhost/auth";
import { ButtonLink, Card, DisplayHeading, MonoLabel, SectionHeading } from "@superhost/ui";

import { ContactForm, resolveServicePrefill } from "../../../features/contact";
import { guestServices, pageMetadata } from "../../../features/marketing";
import { auth } from "../../../lib/auth";
import { contactEmail, contactPhone, contactPhoneHref } from "../../../lib/env";

export const metadata: Metadata = pageMetadata({
  path: "/contact",
  title: "Contact Ebaar Homes — Serviced Apartments in Accra",
  description:
    "Plan a short stay in a private serviced apartment in Accra. Ask about dates, apartments or a booking; we answer every day.",
});

export default async function ContactPage({
  searchParams,
}: {
  searchParams: Promise<{ subject?: string | string[]; service?: string | string[] }>;
}) {
  const query = await searchParams;
  const subject = Array.isArray(query.subject) ? query.subject[0] : query.subject;
  const service = Array.isArray(query.service) ? query.service[0] : query.service;
  const prefill = resolveServicePrefill({ subject, service }, guestServices);
  const session = await auth.api.getSession({ headers: await headers() });
  const user = session?.user;
  const email = user && !isPlaceholderEmail(user.email) ? user.email : "";
  const name = user?.name ?? "";
  const phone = user?.phoneNumber ?? "";
  const hasDetails = contactEmail.length > 0 || (contactPhone.length > 0 && contactPhoneHref);

  return (
    <div className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 py-10 md:px-6 md:py-16">
      <header className="flex max-w-[720px] flex-col gap-3">
        <MonoLabel>Contact</MonoLabel>
        <DisplayHeading as="h1" size="lg">
          Tell us what you need.
        </DisplayHeading>
        <p className="m-0 font-sans text-subheading text-slate">
          An apartment, a date, a booking, a refund or a question about the website. The same people
          answer before, during and after a stay.
        </p>
      </header>

      <div className="mt-10 grid items-start gap-8 lg:grid-cols-[minmax(0,1.15fr)_minmax(0,0.85fr)]">
        <Card className="flex flex-col gap-6">
          <div className="flex flex-col gap-2">
            <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
              Send a message
            </SectionHeading>
            <p className="m-0 font-sans text-body-sm text-slate">
              We answer every day, 08:00 to 20:00. No account is needed.
            </p>
          </div>
          <ContactForm
            name={name}
            email={email}
            phone={phone}
            subject={subject}
            prefill={prefill}
          />
        </Card>

        <div className="flex flex-col gap-4">
          <Card tone="sand" className="flex flex-col gap-4">
            <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
              Talk to us directly
            </SectionHeading>
            {hasDetails ? (
              <ul className="m-0 flex list-none flex-col gap-3 p-0 font-sans text-body">
                {contactEmail ? (
                  <li>
                    <a
                      href={`mailto:${contactEmail}`}
                      className="inline-flex min-h-11 items-center text-clay underline underline-offset-4"
                    >
                      {contactEmail}
                    </a>
                  </li>
                ) : null}
                {contactPhone && contactPhoneHref ? (
                  <li>
                    <a
                      href={contactPhoneHref}
                      className="inline-flex min-h-11 items-center text-clay underline underline-offset-4"
                    >
                      {contactPhone}
                    </a>
                  </li>
                ) : null}
              </ul>
            ) : (
              <p className="m-0 font-sans text-body-sm text-slate">
                Use the form and we will reply by email or phone.
              </p>
            )}
            <p className="m-0 font-sans text-body-sm text-slate">
              We answer every day, 08:00 to 20:00, Ghana time.
            </p>
          </Card>

          <Card className="flex flex-col gap-3">
            <h2 className="m-0 font-sans text-subheading font-medium text-ink">Before you write</h2>
            <p className="m-0 font-sans text-body-sm text-slate">
              The answer may already be on the site.
            </p>
            <div className="flex flex-wrap gap-2">
              <ButtonLink as={Link} href="/#faq" variant="ghost" size="sm">
                Read the FAQ
              </ButtonLink>
              <ButtonLink as={Link} href="/homes" variant="ghost" size="sm">
                See the apartments
              </ButtonLink>
            </div>
          </Card>
        </div>
      </div>
    </div>
  );
}
