"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { type ChangeEvent, startTransition, useActionState, useCallback, useState } from "react";
import { useForm, useWatch } from "react-hook-form";

import type { ActionResult } from "@/lib/action-result";
import {
  Button,
  Card,
  Field,
  FieldError,
  FieldLabel,
  Input,
  PhoneInput,
  type PhoneInputChange,
  SectionHeading,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Tabs,
  TabsList,
  TabsPanel,
  TabsTab,
} from "@superhost/ui";
import {
  type RoutePreview,
  routePreviewInput,
  type RoutePreviewInput,
} from "@superhost/validation";

import { checkRouteAction } from "../actions";
import { ROUTE_LABEL } from "../overview";
import { attemptLine, BLOCKED_SENTENCE, PURPOSE_CHOICES } from "../routing";

type RecipientTab = "phone" | "email";

const TABS: readonly RecipientTab[] = ["phone", "email"];
const TAB_LABEL: Record<RecipientTab, string> = { phone: "Phone", email: "Email" };
const PURPOSE_ITEMS = PURPOSE_CHOICES.map((choice) => ({
  value: choice.value,
  label: choice.label,
}));

export function RouteCheck({ owner }: { owner: boolean }) {
  const [tab, setTab] = useState<RecipientTab>("phone");
  const [state, formAction, pending] = useActionState<ActionResult<RoutePreview> | null, FormData>(
    checkRouteAction,
    null,
  );
  const {
    control,
    handleSubmit,
    setValue,
    formState: { errors },
  } = useForm<RoutePreviewInput>({
    resolver: zodResolver(routePreviewInput),
    defaultValues: { to: "", purpose: "message" },
    mode: "onTouched",
  });
  const to = useWatch({ control, name: "to" });
  const purpose = useWatch({ control, name: "purpose" });
  const off = !owner || pending;

  // The recipient is the active tab's value: switching tabs clears it, so no phone number reaches the email field.
  const onTabChange = useCallback(
    (value: unknown) => {
      if (value !== "phone" && value !== "email") return;
      setTab(value);
      setValue("to", "");
    },
    [setValue],
  );

  const onPhone = useCallback(
    (value: PhoneInputChange) => setValue("to", value.e164 ?? ""),
    [setValue],
  );

  const onEmail = useCallback(
    (event: ChangeEvent<HTMLInputElement>) => setValue("to", event.target.value),
    [setValue],
  );

  const onPurpose = useCallback(
    (value: unknown) => {
      if (value === "message" || value === "otp") setValue("purpose", value);
    },
    [setValue],
  );

  const submit = useCallback(
    (values: RoutePreviewInput) => {
      const data = new FormData();
      data.set("payload", JSON.stringify(values));
      startTransition(() => formAction(data));
    },
    [formAction],
  );

  const toError = errors.to?.message;
  const purposeError = errors.purpose?.message;

  return (
    <Card
      as="section"
      size="sm"
      aria-labelledby="check-route"
      className="flex min-w-0 flex-col gap-5"
    >
      <SectionHeading as="h2" id="check-route" className="text-subheading-lg md:text-subheading-lg">
        Check a route
      </SectionHeading>
      <form noValidate onSubmit={handleSubmit(submit)} className="flex min-w-0 flex-col gap-5">
        <Tabs value={tab} onValueChange={onTabChange} className="flex min-w-0 flex-col gap-4">
          <TabsList aria-label="Recipient">
            {TABS.map((name) => (
              <TabsTab key={name} value={name} disabled={off}>
                {TAB_LABEL[name]}
              </TabsTab>
            ))}
          </TabsList>
          <TabsPanel value="phone" className="min-w-0">
            <PhoneInput
              name="to"
              label="Phone number"
              defaultCountry="GH"
              disabled={off}
              error={toError ?? null}
              onChange={onPhone}
            />
          </TabsPanel>
          <TabsPanel value="email" className="min-w-0">
            <Field invalid={Boolean(toError)} className="min-w-0">
              <FieldLabel>Email address</FieldLabel>
              <Input
                type="email"
                name="to"
                inputMode="email"
                autoComplete="email"
                value={to}
                onChange={onEmail}
                disabled={off}
                aria-invalid={toError ? true : undefined}
                className="min-h-11"
              />
              {toError ? <FieldError match>{toError}</FieldError> : null}
            </Field>
          </TabsPanel>
        </Tabs>

        <Field invalid={Boolean(purposeError)} className="max-w-xs">
          <FieldLabel>Purpose</FieldLabel>
          <Select items={PURPOSE_ITEMS} value={purpose} onValueChange={onPurpose} disabled={off}>
            <SelectTrigger aria-invalid={purposeError ? true : undefined}>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {PURPOSE_ITEMS.map((choice) => (
                <SelectItem key={choice.value} value={choice.value}>
                  {choice.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>

        <div className="flex flex-wrap items-center gap-3">
          <Button type="submit" disabled={off} loading={pending}>
            Check
          </Button>
        </div>
      </form>

      <CheckAnswer state={state} />
    </Card>
  );
}

function CheckAnswer({ state }: { state: ActionResult<RoutePreview> | null }) {
  if (!state) return null;
  if (!state.ok) {
    return (
      <p role="alert" className="m-0 font-sans text-body-sm text-danger">
        {state.error}
      </p>
    );
  }
  const preview = state.data;
  return (
    <div aria-live="polite" className="flex min-w-0 flex-col gap-3 border-t border-mortar pt-4">
      <span className="font-mono text-caption uppercase text-slate">
        {ROUTE_LABEL[preview.route]}
      </span>
      {preview.blocked ? (
        <p className="m-0 font-sans text-body font-medium text-ink">
          {BLOCKED_SENTENCE[preview.blocked]}
        </p>
      ) : (
        <ol className="m-0 flex list-none flex-col gap-2 p-0">
          {preview.attempts.map((attempt, index) => (
            <li key={attempt.provider} className="font-mono text-body-sm text-ink">
              {attemptLine(attempt, index)}
            </li>
          ))}
        </ol>
      )}
      {preview.note ? (
        <p className="m-0 font-sans text-body-sm text-slate">{preview.note}</p>
      ) : null}
    </div>
  );
}
