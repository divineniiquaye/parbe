"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useCallback, useMemo, useState } from "react";
import { useForm } from "react-hook-form";

import {
  Button,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  Tabs,
  TabsList,
  TabsPanel,
  TabsTab,
} from "@superhost/ui";

import { authClient } from "../../../lib/auth-client";
import { type AuthFailure, describeAuthError } from "../errors";
import { signUpSchema, type SignUpValues } from "../schema";
import type { AuthCapabilities } from "../types";
import { authPath } from "../urls";
import { useCountdown } from "../use-countdown";
import { EmailCodeForm } from "./email-code-form";
import { FormMessage } from "./form-message";
import { PhoneCodeForm } from "./phone-code-form";

type TabValue = "password" | "email" | "sms";

/*
 * Creating a guest account (design-tokens.md §6). Every account starts as a guest; one account also
 * works in the staff portal. Password sign-up never signs in by itself: Better Auth emails a code,
 * and `/verify` finishes the job.
 */
export function SignUpForm({
  capabilities,
  next,
  initialEmail = "",
}: {
  capabilities: AuthCapabilities;
  next: string;
  initialEmail?: string;
}) {
  const [tab, setTab] = useState<TabValue>("password");
  const selectTab = useCallback((value: unknown) => {
    if (value === "password" || value === "email" || value === "sms") setTab(value);
  }, []);

  const openEmailTab = useCallback(() => {
    setTab("email");
  }, []);

  const tabs = useMemo(() => {
    const list: Array<{ value: TabValue; label: string }> = [
      { value: "password", label: "Password" },
    ];
    if (capabilities.emailCodes) list.push({ value: "email", label: "Email code" });
    if (capabilities.smsCodes) list.push({ value: "sms", label: "Phone code" });
    return list;
  }, [capabilities.emailCodes, capabilities.smsCodes]);

  return (
    <>
      <Tabs value={tab} onValueChange={selectTab}>
        <TabsList aria-label="How to create your account" className="w-full">
          {tabs.map((item) => (
            <TabsTab
              key={item.value}
              value={item.value}
              className="flex-1 justify-center px-2 sm:px-4"
            >
              {item.label}
            </TabsTab>
          ))}
        </TabsList>

        <TabsPanel value="password" className="pt-6">
          <PasswordSignUpForm next={next} initialEmail={initialEmail} />
        </TabsPanel>

        {capabilities.emailCodes ? (
          <TabsPanel value="email" className="pt-6">
            <EmailCodeForm mode="sign-up" next={next} initialEmail={initialEmail} />
          </TabsPanel>
        ) : null}

        {capabilities.smsCodes ? (
          <TabsPanel value="sms" className="pt-6">
            <PhoneCodeForm
              mode="sign-up"
              next={next}
              smsCountries={capabilities.smsCodeCountries}
              onUseEmail={capabilities.emailCodes ? openEmailTab : undefined}
            />
          </TabsPanel>
        ) : null}
      </Tabs>
      <p className="m-0 mt-5 border-t border-mortar pt-4 font-sans text-body-sm text-slate">
        By creating an account you agree to our{" "}
        <Link href="/terms" className="font-medium text-ink underline underline-offset-4">
          Terms
        </Link>{" "}
        and{" "}
        <Link href="/privacy" className="font-medium text-ink underline underline-offset-4">
          Privacy notice
        </Link>
        .
      </p>
    </>
  );
}

function PasswordSignUpForm({ next, initialEmail }: { next: string; initialEmail: string }) {
  const router = useRouter();
  const [failure, setFailure] = useState<AuthFailure | null>(null);
  const [pending, setPending] = useState(false);
  const retry = useCountdown();
  const form = useForm<SignUpValues>({
    resolver: zodResolver(signUpSchema),
    defaultValues: { name: "", email: initialEmail, password: "" },
    mode: "onTouched",
  });

  async function submit(values: SignUpValues) {
    const email = values.email.trim().toLowerCase();
    setFailure(null);
    setPending(true);
    const { error } = await authClient.signUp.email({
      name: values.name.trim(),
      email,
      password: values.password,
    });
    setPending(false);
    if (error) {
      const described = describeAuthError(error, "password-sign-up");
      setFailure(described);
      if (described.retrySeconds) retry.start(described.retrySeconds);
      return;
    }
    router.push(authPath("/verify", { email, next }));
  }

  return (
    <form
      noValidate
      method="post"
      onSubmit={form.handleSubmit(submit)}
      className="flex flex-col gap-5"
    >
      <Field invalid={Boolean(form.formState.errors.name)}>
        <FieldLabel>Your name</FieldLabel>
        <Input autoComplete="name" {...form.register("name")} />
        {form.formState.errors.name ? (
          <FieldError match>{form.formState.errors.name.message}</FieldError>
        ) : null}
      </Field>

      <Field invalid={Boolean(form.formState.errors.email)}>
        <FieldLabel>Email</FieldLabel>
        <Input
          type="email"
          inputMode="email"
          autoComplete="email"
          spellCheck={false}
          {...form.register("email")}
        />
        {form.formState.errors.email ? (
          <FieldError match>{form.formState.errors.email.message}</FieldError>
        ) : null}
      </Field>

      <Field invalid={Boolean(form.formState.errors.password)}>
        <FieldLabel>Password</FieldLabel>
        <Input type="password" autoComplete="new-password" {...form.register("password")} />
        {form.formState.errors.password ? (
          <FieldError match>{form.formState.errors.password.message}</FieldError>
        ) : (
          <FieldDescription>At least 10 characters.</FieldDescription>
        )}
      </Field>

      <FormMessage message={failure?.message ?? null} />

      <Button type="submit" loading={pending} disabled={retry.running} className="w-full">
        {retry.running ? `Try again in ${retry.seconds} s` : "Create account"}
      </Button>

      <p className="m-0 font-sans text-body-sm text-slate">
        We email a six-digit code to check the address. It expires in five minutes.
      </p>
    </form>
  );
}
