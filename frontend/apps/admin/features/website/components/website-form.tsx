"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { useRouter } from "next/navigation";
import { startTransition, useActionState, useCallback, useEffect, useRef } from "react";
import { useForm, useWatch } from "react-hook-form";

import type { ActionResult } from "@/lib/action-result";
import {
  Button,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  MonoLabel,
  Switch,
  Textarea,
  useToast,
} from "@superhost/ui";
import type { PropertyKind, Website } from "@superhost/validation";

import { saveWebsiteAction } from "../actions";
import {
  blockingProblems,
  nightsIssue,
  websiteBody,
  websiteFormSchema,
  type WebsiteFormValues,
  websiteToValues,
} from "../form";

type FormFields = keyof WebsiteFormValues;

const KNOWN_FIELDS = new Set<FormFields>([
  "slug",
  "published",
  "title",
  "summary",
  "description",
  "neighbourhood",
  "minNights",
  "maxNights",
]);

export function WebsiteForm({
  website,
  webBase,
  kind,
}: {
  website: Website;
  webBase: string | null;
  kind: PropertyKind;
}) {
  const router = useRouter();
  const toast = useToast();
  const save = useCallback(
    (previous: ActionResult<Website> | null, formData: FormData) =>
      saveWebsiteAction(website.propertyId, previous, formData),
    [website.propertyId],
  );
  const [state, formAction, pending] = useActionState<ActionResult<Website> | null, FormData>(
    save,
    null,
  );
  const {
    register,
    handleSubmit,
    control,
    setValue,
    setError,
    formState: { errors },
  } = useForm<WebsiteFormValues>({
    resolver: zodResolver(websiteFormSchema),
    defaultValues: websiteToValues(website),
    mode: "onTouched",
  });

  // `useToast()` returns a fresh object per render, and the success branch refreshes the page.
  // Remembering the last handled result keeps the effect to one run per save, not a refresh loop.
  const handled = useRef<ActionResult<Website> | null>(null);

  const values = useWatch({ control });
  const slug = values.slug ?? website.slug ?? "";
  const published = values.published ?? website.published;
  const summary = values.summary ?? "";
  const description = values.description ?? "";
  const blocked = !website.published && blockingProblems(website).length > 0;
  const isSpace = kind === "space";

  useEffect(() => {
    if (!state || handled.current === state) return;
    handled.current = state;
    if (state.ok) {
      toast.success(
        "Website settings saved",
        state.data.published ? "This home is on the website." : "This home is not published.",
      );
      router.refresh();
      return;
    }
    if (state.fields) {
      for (const [name, message] of Object.entries(state.fields)) {
        if (KNOWN_FIELDS.has(name as FormFields)) {
          setError(name as FormFields, { message });
        }
      }
    }
  }, [state, router, setError, toast]);

  const onPublishedChange = useCallback(
    (checked: boolean) => setValue("published", checked, { shouldDirty: true }),
    [setValue],
  );

  function submit(formValues: WebsiteFormValues) {
    if (!isSpace) {
      const issue = nightsIssue(formValues);
      if (issue) {
        setError(issue.field, { message: issue.message });
        return;
      }
    }
    const payload = new FormData();
    payload.set(
      "payload",
      JSON.stringify(
        websiteBody(isSpace ? { ...formValues, minNights: "1", maxNights: "1" } : formValues),
      ),
    );
    startTransition(() => formAction(payload));
  }

  return (
    <form noValidate method="post" onSubmit={handleSubmit(submit)} className="flex flex-col gap-6">
      <Field invalid={Boolean(errors.slug)}>
        <FieldLabel>Web address</FieldLabel>
        <Input
          {...register("slug")}
          placeholder="osu-garden-flat"
          autoComplete="off"
          spellCheck={false}
          aria-describedby="website-url-preview"
        />
        <FieldDescription id="website-url-preview">
          <MonoLabel className="break-all">
            {webBase ?? ""}
            /homes/{slug.trim() || "your-home"}
          </MonoLabel>
        </FieldDescription>
        {errors.slug ? <FieldError match>{errors.slug.message}</FieldError> : null}
      </Field>

      <Field invalid={Boolean(errors.title)}>
        <FieldLabel>Title</FieldLabel>
        <Input {...register("title")} maxLength={120} />
        <FieldDescription>
          Shown at the top of the home page. Blank uses the property name.
        </FieldDescription>
        {errors.title ? <FieldError match>{errors.title.message}</FieldError> : null}
      </Field>

      <Field invalid={Boolean(errors.summary)}>
        <FieldLabel>Summary</FieldLabel>
        <Input {...register("summary")} maxLength={280} />
        <FieldDescription>
          <MonoLabel>{summary.length} / 280</MonoLabel>
        </FieldDescription>
        {errors.summary ? <FieldError match>{errors.summary.message}</FieldError> : null}
      </Field>

      <Field invalid={Boolean(errors.description)}>
        <FieldLabel>Description</FieldLabel>
        <Textarea {...register("description")} maxLength={5000} className="min-h-48" />
        <FieldDescription>
          <MonoLabel>{description.length} / 5000</MonoLabel>
        </FieldDescription>
        {errors.description ? <FieldError match>{errors.description.message}</FieldError> : null}
      </Field>

      <Field invalid={Boolean(errors.neighbourhood)}>
        <FieldLabel>Neighbourhood</FieldLabel>
        <Input {...register("neighbourhood")} maxLength={80} />
        <FieldDescription>Shown instead of the street address.</FieldDescription>
        {errors.neighbourhood ? (
          <FieldError match>{errors.neighbourhood.message}</FieldError>
        ) : null}
      </Field>

      {isSpace ? (
        <p className="m-0 rounded-btn-sm bg-mist p-3 font-sans text-body-sm text-slate">
          Space bookings cover one day. Guests choose a start and end time within the access hours
          on the property form.
        </p>
      ) : (
        <div className="grid gap-6 sm:grid-cols-2">
          <Field invalid={Boolean(errors.minNights)}>
            <FieldLabel>Minimum nights</FieldLabel>
            <Input {...register("minNights")} type="number" inputMode="numeric" min={1} max={30} />
            {errors.minNights ? <FieldError match>{errors.minNights.message}</FieldError> : null}
          </Field>

          <Field invalid={Boolean(errors.maxNights)}>
            <FieldLabel>Maximum nights</FieldLabel>
            <Input {...register("maxNights")} type="number" inputMode="numeric" min={1} max={90} />
            {errors.maxNights ? <FieldError match>{errors.maxNights.message}</FieldError> : null}
          </Field>
        </div>
      )}

      <label
        htmlFor="website-published"
        className="flex min-h-11 cursor-pointer items-center gap-3"
      >
        <Switch
          id="website-published"
          checked={published}
          onCheckedChange={onPublishedChange}
          disabled={blocked}
          aria-describedby="website-published-hint"
        />
        <span className="flex min-w-0 flex-col">
          <span className="font-sans text-body font-medium text-ink">Published</span>
          <span id="website-published-hint" className="font-sans text-body-sm text-slate">
            {blocked
              ? "Fix the publishing blockers above before switching this on."
              : `On, guests can find and request this ${isSpace ? "space" : "home"} on the website.`}
          </span>
        </span>
      </label>

      <div className="flex flex-wrap items-center justify-between gap-4">
        <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
          {state && !state.ok ? state.error : null}
        </div>
        <Button type="submit" loading={pending}>
          Save website settings
        </Button>
      </div>
    </form>
  );
}
