import Link from "next/link";

import { ButtonLink, Card, DisplayHeading, MonoLabel } from "@superhost/ui";

import { contactEmail, contactPhone, contactPhoneHref } from "../../../lib/env";
import { contact } from "../content";

const LINK = "font-sans text-body text-clay underline underline-offset-4";

export function Contact() {
  const hasDetails = contactEmail.length > 0 || contactPhone.length > 0;

  return (
    <section
      id="contact"
      aria-labelledby="contact-title"
      className="mx-auto max-w-[calc(var(--container-page)+3rem)] px-4 pb-20 md:px-6"
    >
      <Card className="flex flex-col gap-5">
        <MonoLabel>{contact.label}</MonoLabel>
        <DisplayHeading as="h2" size="lg" id="contact-title">
          {contact.title}
        </DisplayHeading>
        <p className="m-0 max-w-[56ch] font-sans text-subheading text-slate">{contact.body}</p>
        {hasDetails ? (
          <ul className="m-0 flex list-none flex-wrap items-center gap-x-8 gap-y-3 p-0">
            {contactEmail ? (
              <li>
                <a href={`mailto:${contactEmail}`} className={LINK}>
                  {contactEmail}
                </a>
              </li>
            ) : null}
            {contactPhone && contactPhoneHref ? (
              <li>
                <a href={contactPhoneHref} className={LINK}>
                  {contactPhone}
                </a>
              </li>
            ) : null}
          </ul>
        ) : null}
        <p className="m-0 font-sans text-body-sm text-slate">{contact.hours}</p>
        {hasDetails ? null : (
          <p className="m-0 font-sans text-body-sm text-slate">
            Use the contact form and we will reply by email or phone.
          </p>
        )}
        <div>
          <ButtonLink as={Link} href="/contact" variant="ghost" size="sm">
            Send us a message
          </ButtonLink>
        </div>
      </Card>
    </section>
  );
}
