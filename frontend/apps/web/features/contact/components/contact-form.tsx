"use client";

import Link from "next/link";
import { type FormEvent, useActionState, useCallback, useState } from "react";

import {
  Button,
  buttonClass,
  Card,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  MonoLabel,
  PhoneInput,
  type PhoneInputChange,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@superhost/ui";

import { submitContactAction } from "../actions";
import { SERVICE_SUBJECT, type ServicePrefill } from "../prefill";
import type { ContactFormState } from "../types";

const SUBJECTS = [
  "Booking a stay",
  "Booking a space",
  "An existing booking",
  "An apartment or space",
  "Refund request",
  SERVICE_SUBJECT,
  "Corporate or extended stay",
  "Something else",
] as const;

const MESSAGE_CLASS =
  "min-h-40 w-full rounded-btn-sm border-[1.5px] border-taupe bg-mist px-3 py-2.5 font-sans text-body text-ink outline-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay aria-invalid:border-danger";

function subjectItems() {
  return SUBJECTS.map((subject) => ({ value: subject, label: subject }));
}

export function ContactForm({
  name,
  email,
  phone,
  subject,
  prefill,
}: {
  name: string;
  email: string;
  phone: string;
  subject?: string;
  prefill?: ServicePrefill | null;
}) {
  const initialSubject = prefill
    ? prefill.subject
    : subject && (SUBJECTS as readonly string[]).includes(subject)
      ? subject
      : "Booking a stay";
  // Only the Select branch names its label explicitly: an `htmlFor` key, even set to undefined,
  // overrides the association the field gives the read-only input.
  const subjectLabelProps = prefill ? {} : { htmlFor: "contact-subject" };
  const [state, formAction, pending] = useActionState<ContactFormState, FormData>(
    submitContactAction,
    {},
  );
  // An unfinished phone is never sent as an empty one: the form stops and PhoneInput says why.
  const [phoneValid, setPhoneValid] = useState(true);
  const onPhoneChange = useCallback((value: PhoneInputChange) => setPhoneValid(value.valid), []);
  const submitContact = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      if (phoneValid) return;
      event.preventDefault();
      event.currentTarget.querySelector<HTMLInputElement>('input[type="tel"]')?.blur();
    },
    [phoneValid],
  );

  if (state.sent) {
    return (
      <Card className="flex flex-col items-start gap-5">
        <MonoLabel>Message sent</MonoLabel>
        <h2 className="m-0 font-sans text-subheading-lg font-book uppercase text-ink">
          We have your message.
        </h2>
        <p className="m-0 max-w-[52ch] font-sans text-body text-slate">
          We answer every day, 08:00 to 20:00. We will reply to the email or phone you gave us.
        </p>
        <Link
          href="/contact"
          prefetch={false}
          replace
          className={buttonClass({ variant: "ghost" })}
        >
          Send another message
        </Link>
      </Card>
    );
  }

  return (
    <form action={formAction} onSubmit={submitContact} className="flex flex-col gap-5">
      <div className="grid gap-5 sm:grid-cols-2">
        <Field invalid={Boolean(state.fields?.name)}>
          <FieldLabel>Your name</FieldLabel>
          <Input
            name="name"
            autoComplete="name"
            maxLength={120}
            defaultValue={name}
            aria-invalid={state.fields?.name ? true : undefined}
          />
          <FieldError match={Boolean(state.fields?.name)}>{state.fields?.name}</FieldError>
        </Field>
        <Field invalid={Boolean(state.fields?.email)}>
          <FieldLabel>Email</FieldLabel>
          <Input
            name="email"
            type="email"
            inputMode="email"
            autoComplete="email"
            maxLength={254}
            defaultValue={email}
            aria-invalid={state.fields?.email ? true : undefined}
          />
          <FieldError match={Boolean(state.fields?.email)}>{state.fields?.email}</FieldError>
        </Field>
      </div>

      <div className="grid gap-5 sm:grid-cols-2">
        <div className="flex flex-col gap-2">
          <PhoneInput
            id="contact-phone"
            name="phone"
            label="Phone (optional)"
            defaultValue={phone.length > 0 ? phone : null}
            defaultCountry="GH"
            error={state.fields?.phone ?? null}
            describedBy="contact-phone-note"
            onChange={onPhoneChange}
          />
          <p id="contact-phone-note" className="m-0 font-sans text-body-sm text-slate">
            A number we can call if we need to.
          </p>
        </div>
        <Field invalid={Boolean(state.fields?.subject)}>
          {/* The Select trigger keeps its id, so its label names it; the locked input is linked by the field. */}
          <FieldLabel {...subjectLabelProps}>Subject</FieldLabel>
          {prefill ? (
            // Forced by the service link: read-only, still submitted with the form.
            <Input
              name="subject"
              readOnly
              defaultValue={initialSubject}
              aria-invalid={state.fields?.subject ? true : undefined}
            />
          ) : (
            <Select name="subject" items={subjectItems()} defaultValue={initialSubject}>
              <SelectTrigger
                id="contact-subject"
                aria-invalid={state.fields?.subject ? true : undefined}
              >
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {SUBJECTS.map((value) => (
                  <SelectItem key={value} value={value}>
                    {value}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          )}
          <FieldError match={Boolean(state.fields?.subject)}>{state.fields?.subject}</FieldError>
        </Field>
      </div>

      <Field invalid={Boolean(state.fields?.message)}>
        <FieldLabel htmlFor="contact-message">Message</FieldLabel>
        <textarea
          id="contact-message"
          name="message"
          rows={7}
          maxLength={4000}
          defaultValue={prefill?.message ?? ""}
          placeholder="Tell us the dates, the apartment or space, or the question."
          aria-invalid={state.fields?.message ? true : undefined}
          className={MESSAGE_CLASS}
        />
        <FieldDescription>
          At least 10 characters, up to 4000. For a refund request, include the booking reference
          and the full reason.
        </FieldDescription>
        <FieldError match={Boolean(state.fields?.message)}>{state.fields?.message}</FieldError>
      </Field>

      <div aria-live="polite" className="font-sans text-body-sm text-danger empty:hidden">
        {state.error}
      </div>

      <div className="flex flex-wrap items-center justify-between gap-4">
        <p className="m-0 max-w-[42ch] font-sans text-body-sm text-slate">
          We use these details only to answer your message.
        </p>
        <Button type="submit" loading={pending}>
          Send message
        </Button>
      </div>
    </form>
  );
}
