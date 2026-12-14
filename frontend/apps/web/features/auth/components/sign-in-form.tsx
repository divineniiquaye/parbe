"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { useRouter } from "next/navigation";
import { useCallback, useMemo, useState } from "react";
import { useForm } from "react-hook-form";

import {
  Button,
  Field,
  FieldError,
  FieldLabel,
  Input,
  Tabs,
  TabsList,
  TabsPanel,
  TabsTab,
} from "@superhost/ui";

import { authClient } from "../../../lib/auth-client";
import { type CodeStep, codeStepFrom } from "../device-code";
import { authErrorCode, type AuthFailure, describeAuthError, deviceCodeFailure } from "../errors";
import { signInSchema, type SignInValues } from "../schema";
import type { AuthCapabilities } from "../types";
import { authPath } from "../urls";
import { useCountdown } from "../use-countdown";
import { DeviceCodeForm } from "./device-code-form";
import { EmailCodeForm } from "./email-code-form";
import { FormMessage } from "./form-message";
import { InlineLink } from "./inline-link";
import { PhoneCodeForm } from "./phone-code-form";

type TabValue = "password" | "email" | "sms";

/*
 * Sign-in with the same-origin auth client (development-plan §13.3): the browser calls
 * `/api/auth/*` on this origin and the server proxies it to the auth host. The tabs follow
 * `GET /v1/public/capabilities`; when a channel is off its tab does not exist.
 */
export function SignInForm({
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
    <Tabs value={tab} onValueChange={selectTab}>
      <TabsList aria-label="How to sign in" className="w-full">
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
        <PasswordSignInForm next={next} initialEmail={initialEmail} />
      </TabsPanel>

      {capabilities.emailCodes ? (
        <TabsPanel value="email" className="pt-6">
          <EmailCodeForm mode="sign-in" next={next} initialEmail={initialEmail} />
        </TabsPanel>
      ) : null}

      {capabilities.smsCodes ? (
        <TabsPanel value="sms" className="pt-6">
          <PhoneCodeForm
            mode="sign-in"
            next={next}
            smsCountries={capabilities.smsCodeCountries}
            onUseEmail={capabilities.emailCodes ? openEmailTab : undefined}
          />
        </TabsPanel>
      ) : null}
    </Tabs>
  );
}

function PasswordSignInForm({ next, initialEmail }: { next: string; initialEmail: string }) {
  const router = useRouter();
  const [failure, setFailure] = useState<AuthFailure | null>(null);
  const [pending, setPending] = useState(false);
  // Set when the password was right but this is a new device: the code step replaces the fields (SEC-02).
  const [challenge, setChallenge] = useState<CodeStep | null>(null);
  const retry = useCountdown();
  const form = useForm<SignInValues>({
    resolver: zodResolver(signInSchema),
    defaultValues: { email: initialEmail, password: "" },
    mode: "onTouched",
  });
  const { setValue } = form;
  const startOver = useCallback(() => {
    setValue("password", "");
    setChallenge(null);
  }, [setValue]);

  async function submit(values: SignInValues) {
    const email = values.email.trim().toLowerCase();
    setFailure(null);
    setPending(true);
    const { data, error } = await authClient.signIn.email({ email, password: values.password });
    setPending(false);

    if (!error) {
      const step = codeStepFrom(data, true);
      if (step) {
        setChallenge(step);
        return;
      }
      router.replace(next);
      router.refresh();
      return;
    }

    if (authErrorCode(error) === "EMAIL_NOT_VERIFIED") {
      // A right password on an unverified account: send the verification code and finish there.
      await authClient.emailOtp.sendVerificationOtp({ email, type: "email-verification" });
      router.push(authPath("/verify", { email, next }));
      return;
    }

    const described = deviceCodeFailure(error) ?? describeAuthError(error, "password-sign-in");
    setFailure(described);
    if (described.retrySeconds) retry.start(described.retrySeconds);
  }

  if (challenge) {
    return <DeviceCodeForm initial={challenge} next={next} onStartOver={startOver} />;
  }

  return (
    <form
      noValidate
      method="post"
      onSubmit={form.handleSubmit(submit)}
      className="flex flex-col gap-5"
    >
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
        <Input type="password" autoComplete="current-password" {...form.register("password")} />
        {form.formState.errors.password ? (
          <FieldError match>{form.formState.errors.password.message}</FieldError>
        ) : null}
      </Field>

      <div className="flex justify-end">
        <InlineLink
          href={authPath("/forgot-password", { next })}
          className="text-body-sm font-normal text-slate"
        >
          Forgot your password?
        </InlineLink>
      </div>

      <FormMessage message={failure?.message ?? null} />

      <Button type="submit" loading={pending} disabled={retry.running} className="w-full">
        {retry.running ? `Try again in ${retry.seconds} s` : "Sign in"}
      </Button>
    </form>
  );
}
