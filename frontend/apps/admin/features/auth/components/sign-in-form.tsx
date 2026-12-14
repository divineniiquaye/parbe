"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import Link from "next/link";
import { startTransition, useActionState, useEffect } from "react";
import { useForm } from "react-hook-form";

import type { ActionResult } from "@/lib/action-result";
import { Button, Field, FieldError, FieldLabel, Input } from "@parbe/ui";

import { signInAction } from "../actions";
import { signInSchema, type SignInValues } from "../schema";

export function SignInForm({ next }: { next: string }) {
  const [state, formAction, pending] = useActionState<ActionResult | null, FormData>(
    signInAction,
    null,
  );
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors },
  } = useForm<SignInValues>({
    resolver: zodResolver(signInSchema),
    defaultValues: { email: "", password: "" },
    mode: "onTouched",
  });

  useEffect(() => {
    if (!state || state.ok || !state.fields) return;
    for (const [name, message] of Object.entries(state.fields)) {
      if (name === "email" || name === "password") setError(name, { message });
    }
  }, [state, setError]);

  function submit(values: SignInValues) {
    const data = new FormData();
    data.set("email", values.email);
    data.set("password", values.password);
    data.set("next", next);
    startTransition(() => formAction(data));
  }

  const serverError = state && !state.ok && !state.fields ? state.error : null;

  return (
    <form noValidate method="post" onSubmit={handleSubmit(submit)} className="flex flex-col gap-5">
      <input type="hidden" name="next" value={next} />
      <Field invalid={Boolean(errors.email)}>
        <FieldLabel>Email</FieldLabel>
        <Input
          type="email"
          autoComplete="email"
          inputMode="email"
          spellCheck={false}
          {...register("email")}
        />
        {errors.email ? <FieldError match>{errors.email?.message}</FieldError> : null}
      </Field>

      <Field invalid={Boolean(errors.password)}>
        <FieldLabel>Password</FieldLabel>
        <Input type="password" autoComplete="current-password" {...register("password")} />
        {errors.password ? <FieldError match>{errors.password?.message}</FieldError> : null}
      </Field>

      <div aria-live="polite" className="font-sans text-body-sm text-danger empty:hidden">
        {serverError}
      </div>

      <Button type="submit" loading={pending} className="w-full">
        Sign in
      </Button>

      <p className="m-0 font-sans text-body-sm text-slate">
        No account yet?{" "}
        <Link
          href="/sign-up"
          className="inline-flex min-h-11 items-center font-medium text-ink underline underline-offset-4"
        >
          Create one
        </Link>
      </p>
    </form>
  );
}
