"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { useRouter } from "next/navigation";
import { useCallback, useState } from "react";
import { useForm } from "react-hook-form";

import {
  Button,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  OtpInput,
} from "@superhost/ui";

import { authClient } from "../../../lib/auth-client";
import { type AuthFailure, describeAuthError } from "../errors";
import { emailCodeRequestSchema, type EmailCodeRequestValues, verifyCodeSchema } from "../schema";
import { useCountdown } from "../use-countdown";
import { FormMessage } from "./form-message";
import { ResendCode } from "./resend-code";

/*
 * Email codes for both signing in and signing up (design-tokens.md §6). Better Auth's email-OTP
 * plugin issues the code and verifies it. A code of type `sign-in` creates the account when the
 * address is new (that is how the plugin supports sign-up without a password); a password sign-up
 * already has an account, so `/verify` uses the `email-verification` code instead.
 */
export function EmailCodeForm({
  mode,
  next,
  initialEmail = "",
}: {
  mode: "sign-in" | "sign-up";
  next: string;
  initialEmail?: string;
}) {
  const router = useRouter();
  const [step, setStep] = useState<"request" | "code">("request");
  const [email, setEmail] = useState(initialEmail.trim().toLowerCase());
  const [name, setName] = useState("");
  const [code, setCode] = useState("");
  const [codeError, setCodeError] = useState<string | null>(null);
  const [failure, setFailure] = useState<AuthFailure | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [sending, setSending] = useState(false);
  const [verifying, setVerifying] = useState(false);
  const { seconds: resendSeconds, start: startResend } = useCountdown();
  const { seconds: retrySeconds, start: startRetry, running: retryRunning } = useCountdown();

  const requestForm = useForm<EmailCodeRequestValues>({
    resolver: zodResolver(emailCodeRequestSchema),
    defaultValues: { name: "", email: initialEmail },
    mode: "onTouched",
  });

  const fail = useCallback(
    (error: unknown, flow: "email-code" | "verify-code") => {
      const described = describeAuthError(error, flow);
      setFailure(described);
      if (described.retrySeconds) startRetry(described.retrySeconds);
    },
    [startRetry],
  );

  const sendCode = useCallback(
    async (address: string): Promise<boolean> => {
      setSending(true);
      setFailure(null);
      setNotice(null);
      const { error } = await authClient.emailOtp.sendVerificationOtp({
        email: address,
        type: "sign-in",
      });
      setSending(false);
      if (error) {
        fail(error, "email-code");
        return false;
      }
      startResend(30);
      setNotice(null);
      return true;
    },
    [fail, startResend],
  );

  async function requestCode(values: EmailCodeRequestValues) {
    const address = values.email.trim().toLowerCase();
    const typedName = (values.name ?? "").trim();
    if (mode === "sign-up" && !typedName) {
      requestForm.setError("name", { message: "Enter your name." });
      return;
    }
    if (!(await sendCode(address))) return;
    setEmail(address);
    setName(typedName);
    setCode("");
    setCodeError(null);
    setStep("code");
  }

  const verifyCode = useCallback(async () => {
    const parsed = verifyCodeSchema.safeParse({ code });
    if (!parsed.success) {
      setCodeError(parsed.error.issues[0]?.message ?? "Enter all six digits.");
      return;
    }
    setCodeError(null);
    setVerifying(true);
    setFailure(null);
    setNotice(null);
    const { error } =
      mode === "sign-up"
        ? await authClient.signIn.emailOtp({ email, otp: code, name })
        : await authClient.signIn.emailOtp({ email, otp: code });
    setVerifying(false);
    if (error) {
      fail(error, "verify-code");
      return;
    }
    router.replace(next);
    router.refresh();
  }, [code, email, fail, mode, name, next, router]);

  const submitCode = useCallback(
    (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      void verifyCode();
    },
    [verifyCode],
  );

  const resendNow = useCallback(() => {
    void sendCode(email);
  }, [email, sendCode]);

  const editEmail = useCallback(() => {
    setStep("request");
    setFailure(null);
    setNotice(null);
    setCode("");
    setCodeError(null);
    startResend(0);
  }, [startResend]);

  if (step === "request") {
    return (
      <form
        noValidate
        method="post"
        onSubmit={requestForm.handleSubmit(requestCode)}
        className="flex flex-col gap-5"
      >
        {mode === "sign-up" ? (
          <Field invalid={Boolean(requestForm.formState.errors.name)}>
            <FieldLabel>Your name</FieldLabel>
            <Input autoComplete="name" {...requestForm.register("name")} />
            {requestForm.formState.errors.name ? (
              <FieldError match>{requestForm.formState.errors.name.message}</FieldError>
            ) : null}
          </Field>
        ) : null}

        <Field invalid={Boolean(requestForm.formState.errors.email)}>
          <FieldLabel>Email</FieldLabel>
          <Input
            type="email"
            inputMode="email"
            autoComplete="email"
            spellCheck={false}
            {...requestForm.register("email")}
          />
          <FieldDescription>Any address works. We email a six-digit code.</FieldDescription>
          {requestForm.formState.errors.email ? (
            <FieldError match>{requestForm.formState.errors.email.message}</FieldError>
          ) : null}
        </Field>

        <FormMessage message={failure?.message ?? null} />

        <Button type="submit" loading={sending} disabled={retryRunning} className="w-full">
          {retryRunning ? `Try again in ${retrySeconds} s` : "Email me a code"}
        </Button>
      </form>
    );
  }

  return (
    <form noValidate method="post" onSubmit={submitCode} className="flex flex-col gap-5">
      <div className="flex flex-col gap-2">
        <span className="font-sans text-body-sm font-medium text-ink">Six-digit code</span>
        <OtpInput
          value={code}
          onChange={setCode}
          label="Six-digit code"
          describedBy="email-code-hint"
          invalid={Boolean(failure) || Boolean(codeError)}
          disabled={verifying}
          autoFocusOnMount
        />
        <p id="email-code-hint" className="m-0 font-sans text-body-sm text-slate">
          Sent to {email}. It expires in five minutes.
        </p>
      </div>

      <FormMessage
        message={failure?.message ?? codeError ?? notice}
        tone={failure || codeError ? "error" : "notice"}
      />

      <Button type="submit" loading={verifying} disabled={retryRunning} className="w-full">
        {retryRunning
          ? `Try again in ${retrySeconds} s`
          : mode === "sign-up"
            ? "Create account"
            : "Sign in"}
      </Button>

      <div className="flex flex-col gap-2 border-t border-mortar pt-4">
        <ResendCode seconds={resendSeconds} pending={sending} onResend={resendNow} />
        <button
          type="button"
          onClick={editEmail}
          className="inline-flex min-h-11 w-fit items-center font-sans text-body-sm text-slate underline underline-offset-4"
        >
          Use a different email
        </button>
      </div>
    </form>
  );
}
