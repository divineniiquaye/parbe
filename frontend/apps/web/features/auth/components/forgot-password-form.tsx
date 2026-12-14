"use client";

import { zodResolver } from "@hookform/resolvers/zod";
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
import {
  emailCodeRequestSchema,
  type EmailCodeRequestValues,
  resetPasswordSchema,
  type ResetPasswordValues,
  verifyCodeSchema,
} from "../schema";
import { authPath } from "../urls";
import { useCountdown } from "../use-countdown";
import { FormMessage } from "./form-message";
import { InlineLink } from "./inline-link";
import { ResendCode } from "./resend-code";

/*
 * Password reset with an emailed code (design-tokens.md §6). Better Auth issues a `forget-password`
 * code; entering it with a new password changes the password and signs nothing in, so the page
 * finishes at the sign-in link.
 */
export function ForgotPasswordForm({
  next,
  emailCodes,
  initialEmail = "",
}: {
  next: string;
  emailCodes: boolean;
  initialEmail?: string;
}) {
  const [step, setStep] = useState<"request" | "reset" | "done">("request");
  const [email, setEmail] = useState("");
  const [code, setCode] = useState("");
  const [codeError, setCodeError] = useState<string | null>(null);
  const [failure, setFailure] = useState<AuthFailure | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [sending, setSending] = useState(false);
  const [resetting, setResetting] = useState(false);
  const { seconds: resendSeconds, start: startResend } = useCountdown();
  const { seconds: retrySeconds, start: startRetry, running: retryRunning } = useCountdown();

  const requestForm = useForm<EmailCodeRequestValues>({
    resolver: zodResolver(emailCodeRequestSchema),
    defaultValues: { email: initialEmail },
    mode: "onTouched",
  });
  const resetForm = useForm<ResetPasswordValues>({
    resolver: zodResolver(resetPasswordSchema),
    defaultValues: { password: "", confirm: "" },
    mode: "onTouched",
  });

  const fail = useCallback(
    (error: unknown, flow: "password-reset" | "verify-code") => {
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
      const { error } = await authClient.emailOtp.requestPasswordReset({ email: address });
      setSending(false);
      if (error) {
        fail(error, "password-reset");
        return false;
      }
      startResend(30);
      setNotice(
        `If ${address} has an account, a six-digit code is on its way. It expires in five minutes.`,
      );
      return true;
    },
    [fail, startResend],
  );

  async function requestCode(values: EmailCodeRequestValues) {
    const address = values.email.trim().toLowerCase();
    if (!(await sendCode(address))) return;
    setEmail(address);
    setCode("");
    setCodeError(null);
    setStep("reset");
  }

  async function resetPassword(values: ResetPasswordValues) {
    const parsed = verifyCodeSchema.safeParse({ code });
    if (!parsed.success) {
      setCodeError(parsed.error.issues[0]?.message ?? "Enter all six digits.");
      return;
    }
    setCodeError(null);
    setResetting(true);
    setFailure(null);
    setNotice(null);
    const { error } = await authClient.emailOtp.resetPassword({
      email,
      otp: code,
      password: values.password,
    });
    setResetting(false);
    if (error) {
      fail(error, "verify-code");
      return;
    }
    setStep("done");
  }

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
    resetForm.reset({ password: "", confirm: "" });
  }, [resetForm, startResend]);

  if (!emailCodes) {
    return (
      <div className="flex flex-col gap-4">
        <p className="m-0 font-sans text-body text-slate">
          Email codes are not set up on this site yet, so we cannot send a reset code. Contact us
          and we will help you back into your account.
        </p>
        <InlineLink href={authPath("/sign-in", { next })}>Back to sign in</InlineLink>
      </div>
    );
  }

  if (step === "done") {
    return (
      <div className="flex flex-col gap-4">
        <p className="m-0 font-sans text-body text-slate">
          Your password is changed. Sign in with the new one.
        </p>
        <InlineLink href={authPath("/sign-in", { next })}>Sign in</InlineLink>
      </div>
    );
  }

  if (step === "request") {
    return (
      <form
        noValidate
        method="post"
        onSubmit={requestForm.handleSubmit(requestCode)}
        className="flex flex-col gap-5"
      >
        <Field invalid={Boolean(requestForm.formState.errors.email)}>
          <FieldLabel>Email</FieldLabel>
          <Input
            type="email"
            inputMode="email"
            autoComplete="email"
            spellCheck={false}
            {...requestForm.register("email")}
          />
          <FieldDescription>The address you used for your account.</FieldDescription>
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
    <form
      noValidate
      method="post"
      onSubmit={resetForm.handleSubmit(resetPassword)}
      className="flex flex-col gap-5"
    >
      <div className="flex flex-col gap-2">
        <span className="font-sans text-body-sm font-medium text-ink">Six-digit code</span>
        <OtpInput
          value={code}
          onChange={setCode}
          label="Six-digit code"
          describedBy="reset-code-hint"
          invalid={Boolean(failure) || Boolean(codeError)}
          disabled={resetting}
          autoFocusOnMount
        />
        <p id="reset-code-hint" className="m-0 font-sans text-body-sm text-slate">
          Sent to {email}. It expires in five minutes.
        </p>
      </div>

      <Field invalid={Boolean(resetForm.formState.errors.password)}>
        <FieldLabel>New password</FieldLabel>
        <Input type="password" autoComplete="new-password" {...resetForm.register("password")} />
        <FieldDescription>At least 10 characters.</FieldDescription>
        {resetForm.formState.errors.password ? (
          <FieldError match>{resetForm.formState.errors.password.message}</FieldError>
        ) : null}
      </Field>

      <Field invalid={Boolean(resetForm.formState.errors.confirm)}>
        <FieldLabel>Repeat the new password</FieldLabel>
        <Input type="password" autoComplete="new-password" {...resetForm.register("confirm")} />
        {resetForm.formState.errors.confirm ? (
          <FieldError match>{resetForm.formState.errors.confirm.message}</FieldError>
        ) : null}
      </Field>

      <FormMessage
        message={failure?.message ?? codeError ?? notice}
        tone={failure || codeError ? "error" : "notice"}
      />

      <Button type="submit" loading={resetting} disabled={retryRunning} className="w-full">
        {retryRunning ? `Try again in ${retrySeconds} s` : "Change my password"}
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
