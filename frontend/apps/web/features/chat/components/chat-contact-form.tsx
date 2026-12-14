"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { type FormEvent, useCallback, useEffect, useId, useState } from "react";
import { useForm } from "react-hook-form";

import {
  Button,
  Field,
  FieldError,
  FieldLabel,
  Input,
  PhoneInput,
  type PhoneInputChange,
} from "@superhost/ui";
import {
  chatContactInput,
  type ChatContactValues,
  optionalPhoneSchema,
} from "@superhost/validation";

import type { ContactResult } from "../use-chat";

export const OFFLINE_LEAD_IN =
  "No one from our team is online right now. Leave your name and an email or phone number so we can reply to you there.";

/*
 * The anonymous visitor's inline contact form, in two modes (design-tokens.md §8.6): "talk" from the
 * Talk to a person button, and "offline" when a free-text send is held because nobody is online. Name,
 * Email and Phone, with at least one way to reply. Signed-in visitors never see it; their account
 * details are used server-side.
 */
export function ChatContactForm({
  mode,
  busy,
  onSubmit,
  onSendWithoutDetails,
  onCancel,
}: {
  mode: "talk" | "offline";
  busy: boolean;
  onSubmit: (values: ChatContactValues) => Promise<ContactResult>;
  onSendWithoutDetails?: () => Promise<ContactResult>;
  onCancel: () => void;
}) {
  const [failure, setFailure] = useState<string | null>(null);
  const form = useForm<ChatContactValues>({
    resolver: zodResolver(chatContactInput),
    defaultValues: { name: "", email: "", phone: "" },
    mode: "onTouched",
  });
  const offline = mode === "offline";
  const leadInId = useId();

  // The phone is E.164 or nothing (design-tokens.md §9.4). An unfinished number stops the send.
  const [phoneValid, setPhoneValid] = useState(true);
  const onPhoneChange = useCallback(
    (value: PhoneInputChange) => {
      setPhoneValid(value.valid);
      form.setValue("phone", value.e164 ?? "", { shouldDirty: true });
    },
    [form],
  );

  // A held message's form takes focus on its Name field, so the reader hears why nothing was sent.
  useEffect(() => {
    if (offline) form.setFocus("name");
  }, [form, offline]);

  const submit = useCallback(
    async (values: ChatContactValues) => {
      // The same Zod refusal the other web forms give for a phone that is not E.164.
      const phone = optionalPhoneSchema.safeParse(values.phone ?? "");
      if (!phone.success) {
        form.setError("phone", {
          message: phone.error.issues[0]?.message ?? "Enter a valid phone number.",
        });
        return;
      }
      setFailure(null);
      const result = await onSubmit(values);
      if (result.ok) return;
      setFailure(result.error ?? null);
      for (const key of ["name", "email", "phone"] as const) {
        const message = result.fields?.[key];
        if (message) form.setError(key, { message });
      }
    },
    [form, onSubmit],
  );

  const submitForm = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      if (!phoneValid) {
        // PhoneInput shows its own sentence once the field is blurred (design-tokens 9.4, on submit).
        event.preventDefault();
        event.currentTarget.querySelector<HTMLInputElement>('input[type="tel"]')?.blur();
        return;
      }
      void form.handleSubmit(submit)(event);
    },
    [form, phoneValid, submit],
  );

  const sendWithout = useCallback(async () => {
    setFailure(null);
    if (!onSendWithoutDetails) return;
    const result = await onSendWithoutDetails();
    if (!result.ok && result.error) setFailure(result.error);
  }, [onSendWithoutDetails]);

  return (
    <form
      noValidate
      aria-label={offline ? "Leave your details" : "Talk to a person"}
      aria-describedby={offline ? leadInId : undefined}
      onSubmit={submitForm}
      className="flex flex-col gap-3 rounded-card-sm border-[1.5px] border-ink bg-paper p-3"
    >
      {offline ? (
        <p id={leadInId} className="m-0 font-sans text-body-sm text-ink">
          {OFFLINE_LEAD_IN}
        </p>
      ) : (
        <p className="m-0 font-sans text-body-sm font-medium text-ink">Talk to a person</p>
      )}
      <Field invalid={Boolean(form.formState.errors.name)}>
        <FieldLabel>Name</FieldLabel>
        <Input autoComplete="name" {...form.register("name")} />
        {form.formState.errors.name ? (
          <FieldError match>{form.formState.errors.name.message}</FieldError>
        ) : null}
      </Field>
      <Field invalid={Boolean(form.formState.errors.email)}>
        <FieldLabel>Email</FieldLabel>
        <Input type="email" autoComplete="email" {...form.register("email")} />
        {form.formState.errors.email ? (
          <FieldError match>{form.formState.errors.email.message}</FieldError>
        ) : null}
      </Field>
      <div className="flex flex-col gap-2">
        <PhoneInput
          id="chat-phone"
          name="phone"
          label="Phone"
          defaultCountry="GH"
          error={form.formState.errors.phone?.message ?? null}
          describedBy="chat-phone-note"
          onChange={onPhoneChange}
        />
        <p id="chat-phone-note" className="m-0 font-sans text-body-sm text-slate">
          Give at least one so we can reply if you leave.
        </p>
      </div>
      <p
        aria-live="polite"
        className={failure ? "m-0 font-sans text-body-sm text-danger" : "sr-only"}
      >
        {failure ?? ""}
      </p>
      <div className="flex flex-wrap items-center gap-2">
        <Button type="submit" size="sm" loading={busy}>
          Send
        </Button>
        {offline ? (
          <Button type="button" variant="ghost" size="sm" disabled={busy} onClick={sendWithout}>
            Send without details
          </Button>
        ) : null}
        <Button type="button" variant="ghost" size="sm" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
