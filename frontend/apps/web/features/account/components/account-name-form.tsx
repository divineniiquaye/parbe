"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { useForm } from "react-hook-form";

import { Button, Field, FieldDescription, FieldError, FieldLabel, Input } from "@superhost/ui";
import { guestProfilePatch, type GuestProfileValues } from "@superhost/validation";

import { authClient } from "../../../lib/auth-client";
import { updateNameAction } from "../actions";

/*
 * The one editable account field. Better Auth is written first (`updateUser`), because the name is a
 * JWT claim the API reads; then the server action mirrors it onto `app.users` with
 * `PATCH /v1/guest/me`. Either step failing leaves the form usable and says so.
 */
export function AccountNameForm({ name }: { name: string }) {
  const router = useRouter();
  const [saving, setSaving] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [ended, setEnded] = useState(false);
  const [saved, setSaved] = useState(false);
  const form = useForm<GuestProfileValues>({
    resolver: zodResolver(guestProfilePatch),
    defaultValues: { name },
    mode: "onTouched",
  });

  async function submit(values: GuestProfileValues) {
    const nextName = values.name.trim();
    setSaved(false);
    setFailure(null);
    setSaving(true);

    const { error } = await authClient.updateUser({ name: nextName });
    if (error) {
      setSaving(false);
      setEnded(error.status === 401);
      setFailure(
        error.status === 401
          ? "Your session has ended. Sign in again to change your name."
          : "We could not save your name. Try again in a moment.",
      );
      return;
    }

    const data = new FormData();
    data.set("name", nextName);
    const result = await updateNameAction(null, data);
    setSaving(false);
    if (!result.ok) {
      setFailure(result.error);
      if (result.fields?.name) form.setError("name", { message: result.fields.name });
      return;
    }
    setSaved(true);
    router.refresh();
  }

  return (
    <form noValidate onSubmit={form.handleSubmit(submit)} className="flex flex-col gap-4">
      <Field invalid={Boolean(form.formState.errors.name)}>
        <FieldLabel>Name</FieldLabel>
        <Input autoComplete="name" {...form.register("name")} />
        <FieldDescription>The name on your booking requests and in our emails.</FieldDescription>
        {form.formState.errors.name ? (
          <FieldError match>{form.formState.errors.name.message}</FieldError>
        ) : null}
      </Field>

      <p
        aria-live="polite"
        className={
          failure
            ? "m-0 min-h-5 font-sans text-body-sm text-danger"
            : "m-0 min-h-5 font-sans text-body-sm text-slate"
        }
      >
        {failure ?? (saved ? "Saved." : "")}
        {ended ? (
          <>
            {" "}
            <Link href="/sign-in" className="font-medium text-ink underline underline-offset-4">
              Sign in
            </Link>
          </>
        ) : null}
      </p>

      <div>
        <Button type="submit" loading={saving}>
          Save name
        </Button>
      </div>
    </form>
  );
}
