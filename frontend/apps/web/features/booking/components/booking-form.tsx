"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { useActionState, useCallback, useState, useTransition } from "react";
import { useForm } from "react-hook-form";

import {
  Button,
  Checkbox,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  PhoneInput,
  type PhoneInputChange,
  Textarea,
} from "@superhost/ui";
import { bookingRequestInput, type BookingRequestValues } from "@superhost/validation";
import type { PublicExperience } from "@superhost/validation";

import { createBookingAction } from "../actions";
import type { BookingFormState } from "../types";
import { BookingExperiences } from "./booking-experiences";

/*
 * The booking request form (design-tokens.md §6). Every field is validated by the contract's own
 * `bookingRequestInput` on both sides, and the server action validates again. The idempotency key is
 * minted once per visit to this page, so a retried submit replays instead of holding the dates twice
 * (api.md §16, review S3).
 */

export interface BookingFormProps {
  propertySlug: string;
  checkIn: string;
  checkOut: string;
  startTime: string;
  endTime: string;
  guests: number;
  guestName: string;
  phone: string;
  idempotencyKey: string;
  experiences: PublicExperience[];
  currency: string;
  stayTotalMinor: number;
}

export function BookingForm({
  propertySlug,
  checkIn,
  checkOut,
  startTime,
  endTime,
  guests,
  guestName,
  phone,
  idempotencyKey,
  experiences,
  currency,
  stayTotalMinor,
}: BookingFormProps) {
  const [state, formAction, actionPending] = useActionState<BookingFormState, FormData>(
    createBookingAction,
    null,
  );
  const [pendingTransition, startTransition] = useTransition();
  const pending = actionPending || pendingTransition;
  const [agreed, setAgreed] = useState(false);
  const [agreedError, setAgreedError] = useState<string | null>(null);
  const [phoneReading, setPhoneReading] = useState<PhoneInputChange>({
    e164: phone.length > 0 ? phone : null,
    country: "GH",
    valid: true,
  });

  const form = useForm<BookingRequestValues>({
    resolver: zodResolver(bookingRequestInput),
    defaultValues: {
      propertySlug,
      checkIn,
      checkOut,
      startTime,
      endTime,
      guestCount: guests,
      guestName,
      contactPhone: phone.length > 0 ? phone : undefined,
      notes: "",
      idempotencyKey,
    },
    mode: "onTouched",
  });

  const fieldError = useCallback(
    (field: keyof BookingRequestValues): string | undefined => {
      const local = form.formState.errors[field]?.message;
      if (typeof local === "string") return local;
      return state?.fields?.[field];
    },
    [form.formState.errors, state],
  );

  const agreementError = agreedError ?? state?.fields?.agreed ?? null;

  // The PhoneInput reports E.164 or nothing; an unfinished number blocks the submit and says so.
  const onPhoneChange = useCallback(
    (value: PhoneInputChange) => {
      setPhoneReading(value);
      form.setValue("contactPhone", value.e164 ?? undefined, { shouldDirty: true });
    },
    [form],
  );

  const toggleAgreed = useCallback((checked: boolean) => {
    setAgreed(checked);
    if (checked) setAgreedError(null);
  }, []);

  const onCheckedChange = useCallback(
    (checked: boolean) => {
      toggleAgreed(checked);
    },
    [toggleAgreed],
  );

  const submit = useCallback(
    (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      if (!agreed) {
        setAgreedError("Tick the box to agree to the house rules.");
        return;
      }
      if (!phoneReading.valid) {
        // Blurring the field makes PhoneInput show its own design-tokens sentence (9.4, on submit).
        event.currentTarget.querySelector<HTMLInputElement>('input[type="tel"]')?.blur();
        return;
      }
      // The experience picker keeps its own state; read its inputs from the form itself.
      const submitted = new FormData(event.currentTarget);
      void form.handleSubmit((values) => {
        setAgreedError(null);
        const data = new FormData();
        data.set("propertySlug", values.propertySlug);
        data.set("checkIn", values.checkIn);
        data.set("checkOut", values.checkOut);
        data.set("startTime", values.startTime ?? startTime);
        data.set("endTime", values.endTime ?? endTime);
        data.set("guestCount", String(values.guestCount));
        data.set("guestName", values.guestName);
        if (values.contactPhone) data.set("contactPhone", values.contactPhone);
        if (values.notes) data.set("notes", values.notes);
        data.set("idempotencyKey", values.idempotencyKey);
        data.set("agreed", "on");
        for (const value of submitted.getAll("experienceIds")) {
          const experienceId = typeof value === "string" ? value : "";
          if (experienceId.length === 0) continue;
          data.append("experienceIds", experienceId);
          const note = submitted.get(`experienceNote.${experienceId}`);
          if (typeof note === "string" && note.trim().length > 0) {
            data.set(`experienceNote.${experienceId}`, note.trim());
          }
        }
        // Inside a transition so `pending` from useActionState updates while the request is in flight.
        startTransition(() => formAction(data));
      })(event);
    },
    [agreed, endTime, form, formAction, phoneReading, startTime],
  );

  return (
    <form noValidate onSubmit={submit} className="flex flex-col gap-5">
      <input type="hidden" {...form.register("propertySlug")} />
      <input type="hidden" {...form.register("checkIn")} />
      <input type="hidden" {...form.register("checkOut")} />
      <input type="hidden" {...form.register("startTime")} />
      <input type="hidden" {...form.register("endTime")} />
      <input type="hidden" {...form.register("idempotencyKey")} />

      <Field invalid={Boolean(fieldError("guestName"))}>
        <FieldLabel>Your name</FieldLabel>
        <Input autoComplete="name" {...form.register("guestName")} />
        <FieldDescription>The name we use on the booking and in our emails.</FieldDescription>
        {fieldError("guestName") ? <FieldError match>{fieldError("guestName")}</FieldError> : null}
      </Field>

      <div className="flex flex-col gap-2">
        <PhoneInput
          id="booking-phone"
          name="contactPhone"
          label="Phone (optional)"
          defaultValue={phone.length > 0 ? phone : null}
          defaultCountry="GH"
          error={fieldError("contactPhone") ?? null}
          describedBy="booking-phone-note"
          onChange={onPhoneChange}
        />
        <p id="booking-phone-note" className="m-0 font-sans text-body-sm text-slate">
          Only if we should call you about this stay.
        </p>
      </div>

      <Field invalid={Boolean(fieldError("notes"))}>
        <FieldLabel>Notes (optional)</FieldLabel>
        <Textarea maxLength={1000} {...form.register("notes")} />
        <FieldDescription>Arrival time, a cot, anything we should know.</FieldDescription>
        {fieldError("notes") ? <FieldError match>{fieldError("notes")}</FieldError> : null}
      </Field>

      <BookingExperiences
        experiences={experiences}
        currency={currency}
        stayTotalMinor={stayTotalMinor}
        error={state?.fields?.experiences}
      />

      <div className="flex flex-col gap-2">
        <div className="flex items-start gap-3">
          <Checkbox
            checked={agreed}
            onCheckedChange={onCheckedChange}
            aria-labelledby="agree-house-rules"
            aria-invalid={agreementError ? true : undefined}
          />
          <span id="agree-house-rules" className="font-sans text-body-sm leading-[1.4] text-slate">
            I agree to the house rules.
          </span>
        </div>
        {agreementError ? (
          <p className="m-0 font-sans text-body-sm text-danger" aria-live="polite">
            {agreementError}
          </p>
        ) : null}
      </div>

      <p
        aria-live="polite"
        className={
          state?.error
            ? "m-0 font-sans text-body-sm text-danger"
            : "m-0 min-h-5 font-sans text-body-sm text-slate"
        }
      >
        {state?.error ?? ""}
      </p>

      <div>
        <Button type="submit" loading={pending}>
          Send request
        </Button>
      </div>
    </form>
  );
}
