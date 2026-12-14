"use client";

import { type FormEvent, startTransition, useActionState, useCallback, useState } from "react";

import type { ActionResult } from "@/lib/action-result";
import {
  Button,
  Combobox,
  ComboboxContent,
  ComboboxInput,
  ComboboxItem,
  Field,
  FieldError,
  FieldLabel,
  Input,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  toastManager,
} from "@superhost/ui";
import type { Org } from "@superhost/validation";

import { updateOrgAction } from "../actions";
import { CURRENCY_OPTIONS, TIMEZONE_OPTIONS } from "../zones";

function zoneList(current: string): readonly string[] {
  return TIMEZONE_OPTIONS.includes(current as (typeof TIMEZONE_OPTIONS)[number])
    ? TIMEZONE_OPTIONS
    : [current, ...TIMEZONE_OPTIONS];
}

function currencyChoices(current: string): { value: string; label: string }[] {
  const codes: readonly string[] = CURRENCY_OPTIONS.includes(
    current as (typeof CURRENCY_OPTIONS)[number],
  )
    ? CURRENCY_OPTIONS
    : [current, ...CURRENCY_OPTIONS];
  return codes.map((code) => ({ value: code, label: code }));
}

export function OrgSettingsForm({ org }: { org: Org }) {
  const [localError, setLocalError] = useState<string | null>(null);
  const [state, formAction, pending] = useActionState<ActionResult<Org> | null, FormData>(
    async (previous, formData) => {
      const result = await updateOrgAction(previous, formData);
      if (result.ok) toastManager.add({ title: "Settings saved", type: "success" });
      return result;
    },
    null,
  );

  const fields = state && !state.ok ? state.fields : undefined;

  const submit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const form = new FormData(event.currentTarget);
      const name = String(form.get("name") ?? "").trim();
      if (name === "") {
        setLocalError("Give the organization a name.");
        return;
      }
      setLocalError(null);
      const payload = new FormData();
      payload.set(
        "payload",
        JSON.stringify({
          name,
          defaultCurrency: String(form.get("defaultCurrency") ?? ""),
          timezone: String(form.get("timezone") ?? ""),
        }),
      );
      startTransition(() => formAction(payload));
    },
    [formAction],
  );

  return (
    <form
      key={`${org.name}-${org.defaultCurrency}-${org.timezone}`}
      noValidate
      onSubmit={submit}
      className="flex flex-col gap-6"
    >
      <div className="grid grid-cols-1 gap-5 @md:grid-cols-2">
        <Field className="@md:col-span-2">
          <FieldLabel>Organization name</FieldLabel>
          <Input name="name" defaultValue={org.name} maxLength={120} autoComplete="organization" />
          {fields?.name ? <FieldError match>{fields.name}</FieldError> : null}
        </Field>
        <Field>
          <FieldLabel>Default currency</FieldLabel>
          <Select
            name="defaultCurrency"
            items={currencyChoices(org.defaultCurrency)}
            defaultValue={org.defaultCurrency}
          >
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {currencyChoices(org.defaultCurrency).map((choice) => (
                <SelectItem key={choice.value} value={choice.value}>
                  {choice.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <Field>
          <FieldLabel>Timezone</FieldLabel>
          <Combobox items={zoneList(org.timezone)} name="timezone" defaultValue={org.timezone}>
            <ComboboxInput placeholder="Search time zones" autoComplete="off" />
            <ComboboxContent>
              {(zone: string) => (
                <ComboboxItem key={zone} value={zone}>
                  {zone}
                </ComboboxItem>
              )}
            </ComboboxContent>
          </Combobox>
        </Field>
      </div>
      <p className="m-0 font-sans text-body-sm text-slate">
        Stay dates and check-out times are read in this timezone. Money shows in the default
        currency; each cost keeps the currency it was entered in.
      </p>
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div aria-live="polite" className="font-sans text-body-sm text-danger empty:hidden">
          {localError ?? (state && !state.ok ? state.error : null)}
        </div>
        <Button type="submit" loading={pending}>
          Save settings
        </Button>
      </div>
    </form>
  );
}
