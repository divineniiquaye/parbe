"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { startTransition, useActionState, useCallback, useEffect, useState } from "react";
import { useForm } from "react-hook-form";

import type { ActionResult } from "@/lib/action-result";
import { authClient } from "@/lib/auth-client";
import {
  Button,
  Field,
  FieldError,
  FieldLabel,
  Input,
  OtpInput,
  PhoneInput,
  Tabs,
  TabsList,
  TabsPanel,
  TabsTab,
} from "@superhost/ui";
import { formatPhone } from "@superhost/validation";

import { signInAction } from "../actions";
import type { CodeStep } from "../device-code";
import { GHANA_PREFIXES, SMS_SIGN_IN_MESSAGE, smsCodeNumber } from "../phone-rules";
import { signInSchema, type SignInValues } from "../schema";
import { DeviceCodeStep } from "./device-code-step";

function PasswordSignInForm({ next, onRestart }: { next: string; onRestart: () => void }) {
  const [state, formAction, pending] = useActionState<
    ActionResult<CodeStep | undefined> | null,
    FormData
  >(signInAction, null);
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

  if (state?.ok && state.data) {
    return <DeviceCodeStep initial={state.data} next={next} onStartOver={onRestart} />;
  }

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

      <p className="m-0 -mt-3 text-right font-sans text-body-sm text-slate">
        Forgot your password?{" "}
        <a
          href={`${process.env.NEXT_PUBLIC_WEB_URL ?? "http://localhost:3000"}/forgot-password`}
          className="inline-flex min-h-11 items-center font-medium text-ink underline underline-offset-4"
        >
          Reset it on the website
        </a>
      </p>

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

interface PhoneAuthError {
  code?: string;
  status?: number;
}

function phoneError(error: PhoneAuthError, phase: "send" | "verify"): string {
  if (error.status === 429 || error.code === "TOO_MANY_ATTEMPTS") {
    return "Too many tries. Wait a minute, then try again.";
  }
  if (phase === "send") {
    return "We could not send a code. Check the number and try again.";
  }
  return "That code is wrong or has expired. Ask for a new one.";
}

function PhoneSignInForm({ next }: { next: string }) {
  const router = useRouter();
  const [step, setStep] = useState<"phone" | "code">("phone");
  const [phone, setPhone] = useState("");
  const [code, setCode] = useState("");
  const [failure, setFailure] = useState<string | null>(null);
  const [sending, setSending] = useState(false);
  const [verifying, setVerifying] = useState(false);
  const [seconds, setSeconds] = useState(0);

  useEffect(() => {
    if (seconds <= 0) return;
    const timer = setTimeout(() => setSeconds((value) => value - 1), 1000);
    return () => clearTimeout(timer);
  }, [seconds]);

  const send = useCallback(async (target: string) => {
    setSending(true);
    setFailure(null);
    const { error } = await authClient.phoneNumber.sendOtp({ phoneNumber: target });
    setSending(false);
    if (error) {
      setFailure(phoneError(error, "send"));
      return false;
    }
    setStep("code");
    setSeconds(30);
    return true;
  }, []);

  // The code goes only to a Ghana mobile; the check runs before any call, so a refused number sends nothing.
  const requestCode = useCallback(
    (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const parsed = smsCodeNumber(new FormData(event.currentTarget).get("phone"));
      if (!parsed) {
        setFailure(SMS_SIGN_IN_MESSAGE);
        return;
      }
      setPhone(parsed);
      void send(parsed);
    },
    [send],
  );

  const verify = useCallback(
    async (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      if (!/^\d{6}$/.test(code)) {
        setFailure("Enter the six-digit code.");
        return;
      }
      setVerifying(true);
      setFailure(null);
      const { error } = await authClient.phoneNumber.verify({ phoneNumber: phone, code });
      setVerifying(false);
      if (error) {
        setFailure(phoneError(error, "verify"));
        return;
      }
      router.replace(next);
      router.refresh();
    },
    [code, next, phone, router],
  );

  const resend = useCallback(() => {
    if (seconds > 0 || sending) return;
    void send(phone);
  }, [phone, seconds, send, sending]);

  const editNumber = useCallback(() => {
    setStep("phone");
    setCode("");
    setFailure(null);
    setSeconds(0);
  }, []);

  const clearFailure = useCallback(() => setFailure(null), []);

  if (step === "code") {
    return (
      <form noValidate method="post" onSubmit={verify} className="flex flex-col gap-5">
        <div className="flex flex-col gap-2">
          <span className="font-sans text-body-sm font-medium text-ink">Six-digit code</span>
          <OtpInput
            value={code}
            onChange={setCode}
            label="Six-digit code"
            describedBy="staff-phone-hint"
            invalid={Boolean(failure)}
            disabled={verifying}
            autoFocusOnMount
          />
          <p id="staff-phone-hint" className="m-0 font-sans text-body-sm text-slate">
            Sent by SMS to {formatPhone(phone)}. It expires in five minutes.
          </p>
        </div>

        <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
          {failure}
        </div>

        <Button type="submit" loading={verifying} className="w-full">
          Verify and sign in
        </Button>

        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-mortar pt-4">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            onClick={resend}
            disabled={seconds > 0 || sending}
            loading={sending}
          >
            {seconds > 0 ? `Send a new code in ${seconds} s` : "Send a new code"}
          </Button>
          <button
            type="button"
            onClick={editNumber}
            className="inline-flex min-h-11 items-center font-sans text-body-sm text-slate underline underline-offset-4"
          >
            Use a different number
          </button>
        </div>
      </form>
    );
  }

  return (
    <form noValidate method="post" onSubmit={requestCode} className="flex flex-col gap-5">
      <PhoneInput
        id="staff-phone"
        name="phone"
        label="Mobile number"
        required
        allowedPrefixes={GHANA_PREFIXES}
        countryRuleMessage={SMS_SIGN_IN_MESSAGE}
        error={failure}
        describedBy="staff-phone-note"
        onChange={clearFailure}
        disabled={sending}
      />
      <p id="staff-phone-note" className="m-0 font-sans text-body-sm text-slate">
        A Ghana number. Include +233 if you are abroad.
      </p>

      <Button type="submit" loading={sending} className="w-full">
        Send me a code
      </Button>
      <p className="m-0 font-sans text-body-sm text-slate">
        A new number creates an account. Staff access still needs an invitation.
      </p>
    </form>
  );
}

export function SignInForm({ next }: { next: string }) {
  // Bumped by "Start again" so the password panel mounts fresh, with no leftover action state.
  const [attempt, setAttempt] = useState(0);
  const restart = useCallback(() => setAttempt((value) => value + 1), []);

  return (
    <Tabs defaultValue="password">
      <TabsList aria-label="How to sign in" className="w-full">
        <TabsTab value="password" className="flex-1 justify-center">
          Password
        </TabsTab>
        <TabsTab value="phone" className="flex-1 justify-center">
          Phone code
        </TabsTab>
      </TabsList>
      <TabsPanel value="password" className="pt-6">
        <PasswordSignInForm key={attempt} next={next} onRestart={restart} />
      </TabsPanel>
      <TabsPanel value="phone" className="pt-6">
        <PhoneSignInForm next={next} />
      </TabsPanel>
    </Tabs>
  );
}
