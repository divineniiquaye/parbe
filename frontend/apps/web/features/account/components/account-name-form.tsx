"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { useForm } from "react-hook-form";
import { z } from "zod";

import { Button, Field, FieldDescription, FieldError, FieldLabel, Input } from "@parbe/ui";

import { authClient } from "../../../lib/auth-client";

const nameSchema = z.object({
  name: z.string().trim().min(1, "Enter your name.").max(120, "Use at most 120 characters."),
});

type NameValues = z.infer<typeof nameSchema>;

/*
 * The one editable profile field. Better Auth stores the name, and the API mirrors it from the token on
 * the next request, so no second write is needed.
 */
export function AccountNameForm({ name }: { name: string }) {
  const router = useRouter();
  const [saving, setSaving] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const form = useForm<NameValues>({
    resolver: zodResolver(nameSchema),
    defaultValues: { name },
    mode: "onTouched",
  });

  async function submit(values: NameValues) {
    setSaved(false);
    setFailure(null);
    setSaving(true);
    const { error } = await authClient.updateUser({ name: values.name });
    setSaving(false);
    if (error) {
      setFailure(
        error.status === 401
          ? "Your session has ended. Sign in again to change your name."
          : "We could not save your name. Try again in a moment.",
      );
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
        <FieldDescription>The name shown on your account and to your team.</FieldDescription>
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
      </p>

      <div>
        <Button type="submit" loading={saving}>
          Save name
        </Button>
      </div>
    </form>
  );
}
