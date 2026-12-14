"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { useRouter } from "next/navigation";
import { startTransition, useActionState, useEffect, useId, useState } from "react";
import { type Control, useController, useForm, useWatch } from "react-hook-form";

import type { ActionResult } from "@/lib/action-result";
import { useSelectChange } from "@/lib/select-change";
import {
  Button,
  buttonClass,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
  Textarea,
  toastManager,
} from "@superhost/ui";

import {
  emptyExperienceValues,
  EXPERIENCE_CURRENCIES,
  experienceFormSchema,
  type ExperienceFormValues,
  experienceToValues,
  toExperienceBody,
} from "../form";
import type { Experience } from "../types";

type SaveAction = (
  previous: ActionResult<{ id: string }> | null,
  formData: FormData,
) => Promise<ActionResult<{ id: string }>>;

const PRICING_ITEMS: Record<ExperienceFormValues["pricingMode"], string> = {
  fixed: "Fixed price",
  dynamic: "Price on request",
};

const SERVER_FIELDS: Record<string, keyof ExperienceFormValues | undefined> = {
  title: "title",
  summary: "summary",
  priceMinor: "price",
  currency: "currency",
  imageUrl: "imageUrl",
  position: "position",
  active: "active",
};

function currencyChoices(current: string): { value: string; label: string }[] {
  const codes: readonly string[] = EXPERIENCE_CURRENCIES.includes(
    current as (typeof EXPERIENCE_CURRENCIES)[number],
  )
    ? EXPERIENCE_CURRENCIES
    : [current, ...EXPERIENCE_CURRENCIES];
  return codes.map((code) => ({ value: code, label: code }));
}

export function ExperienceDialog({
  mode,
  experience,
  defaultCurrency,
  action,
  trigger,
  triggerClassName,
}: {
  mode: "create" | "edit";
  experience?: Experience;
  defaultCurrency: string;
  action: SaveAction;
  trigger: string;
  triggerClassName?: string;
}) {
  const router = useRouter();
  const ids = useId();
  const [open, setOpen] = useState(false);
  const {
    register,
    control,
    handleSubmit,
    reset,
    setError,
    formState: { errors },
  } = useForm<ExperienceFormValues>({
    resolver: zodResolver(experienceFormSchema),
    defaultValues: experience
      ? experienceToValues(experience)
      : emptyExperienceValues(defaultCurrency),
    mode: "onTouched",
  });
  const [state, formAction, pending] = useActionState<
    ActionResult<{ id: string }> | null,
    FormData
  >(async (previous, formData) => {
    const result = await action(previous, formData);
    if (result.ok) {
      setOpen(false);
      toastManager.add({
        title: mode === "create" ? "Experience added" : "Experience saved",
        type: "success",
      });
      if (mode === "create") reset();
      router.refresh();
    }
    return result;
  }, null);

  const pricingMode = useWatch({ control, name: "pricingMode" });
  const currency = useWatch({ control, name: "currency" });
  const active = useController({ control, name: "active" });
  const fixed = pricingMode === "fixed";

  // A server rule that names a field lands on that field; everything else stays in the form bar.
  useEffect(() => {
    if (!state || state.ok || !state.fields) return;
    for (const [name, message] of Object.entries(state.fields)) {
      const field = SERVER_FIELDS[name];
      if (field) setError(field, { message });
    }
  }, [setError, state]);

  function submit(values: ExperienceFormValues) {
    const body = toExperienceBody(values, mode);
    if (!body) {
      setError("price", { message: "Enter a price greater than zero." });
      return;
    }
    const data = new FormData();
    data.set("payload", JSON.stringify(body));
    startTransition(() => formAction(data));
  }

  const serverError = state && !state.ok ? state.error : null;

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger className={triggerClassName ?? buttonClass({ size: "sm" })}>
        {trigger}
      </DialogTrigger>
      <DialogContent className="max-h-[calc(100dvh-2rem)] max-w-xl overflow-y-auto">
        <DialogTitle>{mode === "create" ? "New experience" : "Edit experience"}</DialogTitle>
        <DialogDescription>
          {mode === "create"
            ? "Experiences are optional extras a guest can add to a booking request. Dynamic prices are quoted after the request is accepted."
            : "Changes apply to future bookings. Stays that already added this experience keep the price they were given."}
        </DialogDescription>

        <form noValidate onSubmit={handleSubmit(submit)} className="mt-6 flex flex-col gap-5">
          <Field invalid={Boolean(errors.title)}>
            <FieldLabel>Title</FieldLabel>
            <Input maxLength={120} {...register("title")} />
            <FieldDescription>For example, Airport pickup and drop-off.</FieldDescription>
            {errors.title ? <FieldError match>{errors.title.message}</FieldError> : null}
          </Field>

          <Field invalid={Boolean(errors.summary)}>
            <FieldLabel>Summary</FieldLabel>
            <Textarea
              maxLength={300}
              {...register("summary")}
              placeholder="A driver to meet you on arrival or take you to your flight."
            />
            {errors.summary ? <FieldError match>{errors.summary.message}</FieldError> : null}
          </Field>

          <div className="grid grid-cols-1 gap-5 sm:grid-cols-2">
            <PricingField control={control} />
            <CurrencyField control={control} />
          </div>

          {fixed ? (
            <Field invalid={Boolean(errors.price)}>
              <FieldLabel>Price</FieldLabel>
              <Input inputMode="decimal" placeholder="450.00" {...register("price")} />
              <FieldDescription>
                The amount in {currency || "the chosen currency"}, paid with the booking. Do not
                type the currency code.
              </FieldDescription>
              {errors.price ? <FieldError match>{errors.price.message}</FieldError> : null}
            </Field>
          ) : (
            <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
              A price on request adds nothing to the booking now. You quote it after the request is
              confirmed, and the guest pays it with the stay.
            </p>
          )}

          <Field invalid={Boolean(errors.imageUrl)}>
            <FieldLabel>Image URL</FieldLabel>
            <Input
              inputMode="url"
              placeholder="/experiences/airport.webp"
              {...register("imageUrl")}
            />
            <FieldDescription>
              A site path such as /experiences/airport.webp or an https URL
            </FieldDescription>
            {errors.imageUrl ? <FieldError match>{errors.imageUrl.message}</FieldError> : null}
          </Field>

          <div className="grid grid-cols-1 gap-5 sm:grid-cols-2">
            <Field invalid={Boolean(errors.position)}>
              <FieldLabel>Position</FieldLabel>
              <Input
                type="number"
                inputMode="numeric"
                min={0}
                max={999}
                {...register("position")}
              />
              <FieldDescription>Lower numbers show first on the website.</FieldDescription>
              {errors.position ? <FieldError match>{errors.position.message}</FieldError> : null}
            </Field>

            <div className="flex flex-col gap-2">
              <span className="font-sans text-body-sm font-medium text-ink">Active</span>
              <label
                htmlFor={`${ids}-active`}
                className="flex min-h-11 cursor-pointer items-center gap-3"
              >
                <Switch
                  id={`${ids}-active`}
                  checked={active.field.value}
                  onCheckedChange={active.field.onChange}
                />
                <span className="font-sans text-body-sm text-slate">
                  Active experiences appear on the website.
                </span>
              </label>
            </div>
          </div>

          <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
            {serverError}
          </div>

          <div className="flex flex-wrap justify-end gap-3">
            <Button type="submit" loading={pending}>
              {mode === "create" ? "Add experience" : "Save experience"}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function PricingField({ control }: { control: Control<ExperienceFormValues> }) {
  const { field } = useController({ control, name: "pricingMode" });
  const onValueChange = useSelectChange(field.onChange);
  return (
    <Field>
      <FieldLabel>Pricing</FieldLabel>
      <Select items={PRICING_ITEMS} value={field.value} onValueChange={onValueChange}>
        <SelectTrigger>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="fixed">{PRICING_ITEMS.fixed}</SelectItem>
          <SelectItem value="dynamic">{PRICING_ITEMS.dynamic}</SelectItem>
        </SelectContent>
      </Select>
    </Field>
  );
}

function CurrencyField({ control }: { control: Control<ExperienceFormValues> }) {
  const { field } = useController({ control, name: "currency" });
  const onValueChange = useSelectChange(field.onChange);
  const choices = currencyChoices(field.value);
  return (
    <Field>
      <FieldLabel>Currency</FieldLabel>
      <Select items={choices} value={field.value} onValueChange={onValueChange}>
        <SelectTrigger>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {choices.map((choice) => (
            <SelectItem key={choice.value} value={choice.value}>
              {choice.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Field>
  );
}
