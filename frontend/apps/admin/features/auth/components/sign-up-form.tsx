"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import Link from "next/link";
import { startTransition, useActionState, useEffect } from "react";
import { useForm } from "react-hook-form";

import type { ActionResult } from "@/lib/action-result";
import { Button, Field, FieldDescription, FieldError, FieldLabel, Input } from "@superhost/ui";

import { signUpAction } from "../actions";
import { signUpSchema, type SignUpValues } from "../schema";

export function SignUpForm({ initialEmail = "" }: { initialEmail?: string }) {
  const invited = initialEmail.length > 0;
  const [state, formAction, pending] = useActionState<ActionResult | null, FormData>(
    signUpAction,
    null,
  );
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors },
  } = useForm<SignUpValues>({
    resolver: zodResolver(signUpSchema),
    defaultValues: { name: "", email: initialEmail, password: "" },
    mode: "onTouched",
  });

  useEffect(() => {
    if (!state || state.ok || !state.fields) return;
    for (const [name, message] of Object.entries(state.fields)) {
      if (name === "name" || name === "email" || name === "password") {
        setError(name, { message });
      }
    }
  }, [state, setError]);

  function submit(values: SignUpValues) {
    const data = new FormData();
    data.set("name", values.name);
    data.set("email", values.email);
    data.set("password", values.password);
    startTransition(() => formAction(data));
  }

  const serverError = state && !state.ok && !state.fields ? state.error : null;

  return (
    <form noValidate method="post" onSubmit={handleSubmit(submit)} className="flex flex-col gap-5">
      <Field invalid={Boolean(errors.name)}>
        <FieldLabel>Your name</FieldLabel>
        <Input autoComplete="name" {...register("name")} />
        {errors.name ? <FieldError match>{errors.name.message}</FieldError> : null}
      </Field>

      <Field invalid={Boolean(errors.email)}>
        <FieldLabel>Email</FieldLabel>
        <Input
          type="email"
          autoComplete="email"
          inputMode="email"
          spellCheck={false}
          readOnly={invited}
          aria-describedby={invited ? "invited-email-hint" : undefined}
          className={invited ? "bg-mist text-slate" : undefined}
          {...register("email")}
        />
        <FieldDescription>
          {invited
            ? "Your invitation was sent to this address. Ask an owner for a new one if it is wrong."
            : "Your team invitations are matched to this email."}
        </FieldDescription>
        {errors.email ? <FieldError match>{errors.email.message}</FieldError> : null}
      </Field>

      <Field invalid={Boolean(errors.password)}>
        <FieldLabel>Password</FieldLabel>
        <Input type="password" autoComplete="new-password" {...register("password")} />
        {errors.password ? <FieldError match>{errors.password.message}</FieldError> : null}
      </Field>

      <div aria-live="polite" className="font-sans text-body-sm text-danger empty:hidden">
        {serverError}
      </div>

      <Button type="submit" loading={pending} className="w-full">
        Create account
      </Button>

      <p className="m-0 font-sans text-body-sm text-slate">
        Already have an account?{" "}
        <Link
          href="/sign-in"
          className="inline-flex min-h-11 items-center font-medium text-ink underline underline-offset-4"
        >
          Sign in
        </Link>
      </p>
    </form>
  );
}
