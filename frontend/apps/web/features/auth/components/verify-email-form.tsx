"use client";

import { useRouter } from "next/navigation";
import { useCallback, useState } from "react";

import { Button, OtpInput } from "@superhost/ui";

import { authClient } from "../../../lib/auth-client";
import { type AuthFailure, describeAuthError } from "../errors";
import { verifyCodeSchema } from "../schema";
import { authPath } from "../urls";
import { useCountdown } from "../use-countdown";
import { FormMessage } from "./form-message";
import { InlineLink } from "./inline-link";
import { ResendCode } from "./resend-code";

/*
 * Where password sign-up lands (`/verify?email=`). Better Auth's `email-verification` code signs
 * the guest in when it is right (`autoSignInAfterVerification`), so the next page is the one they
 * asked for. A guest arriving from an unverified sign-in also gets a fresh code here.
 */
export function VerifyEmailForm({ email, next }: { email: string; next: string }) {
  const router = useRouter();
  const [code, setCode] = useState("");
  const [codeError, setCodeError] = useState<string | null>(null);
  const [failure, setFailure] = useState<AuthFailure | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [verifying, setVerifying] = useState(false);
  const [sending, setSending] = useState(false);
  const { seconds: resendSeconds, start: startResend } = useCountdown(30);
  const { seconds: retrySeconds, start: startRetry, running: retryRunning } = useCountdown();

  const fail = useCallback(
    (error: unknown, flow: "email-code" | "verify-code") => {
      const described = describeAuthError(error, flow);
      setFailure(described);
      if (described.retrySeconds) startRetry(described.retrySeconds);
    },
    [startRetry],
  );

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
    const { error } = await authClient.emailOtp.verifyEmail({ email, otp: code });
    setVerifying(false);
    if (error) {
      fail(error, "verify-code");
      return;
    }
    router.replace(next);
    router.refresh();
  }, [code, email, fail, next, router]);

  const submitCode = useCallback(
    (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      void verifyCode();
    },
    [verifyCode],
  );

  const sendCode = useCallback(async () => {
    setSending(true);
    setFailure(null);
    setNotice(null);
    const { error } = await authClient.emailOtp.sendVerificationOtp({
      email,
      type: "email-verification",
    });
    setSending(false);
    if (error) {
      fail(error, "email-code");
      return;
    }
    startResend(30);
    setNotice("A new code is on its way. It expires in five minutes.");
  }, [email, fail, startResend]);

  const resendNow = useCallback(() => {
    void sendCode();
  }, [sendCode]);

  return (
    <form noValidate method="post" onSubmit={submitCode} className="flex flex-col gap-5">
      <div className="flex flex-col gap-2">
        <span className="font-sans text-body-sm font-medium text-ink">Six-digit code</span>
        <OtpInput
          value={code}
          onChange={setCode}
          label="Six-digit code"
          describedBy="verify-code-hint"
          invalid={Boolean(failure) || Boolean(codeError)}
          disabled={verifying}
          autoFocusOnMount
        />
        <p id="verify-code-hint" className="m-0 font-sans text-body-sm text-slate">
          The code expires in five minutes. Six digits, no spaces.
        </p>
      </div>

      <FormMessage
        message={failure?.message ?? codeError ?? notice}
        tone={failure || codeError ? "error" : "notice"}
      />

      <Button type="submit" loading={verifying} disabled={retryRunning} className="w-full">
        {retryRunning ? `Try again in ${retrySeconds} s` : "Verify and sign in"}
      </Button>

      <div className="flex flex-col gap-2 border-t border-mortar pt-4">
        <ResendCode seconds={resendSeconds} pending={sending} onResend={resendNow} />
        <InlineLink
          href={authPath("/sign-up", { email, next })}
          className="text-body-sm font-normal text-slate"
        >
          Use a different email
        </InlineLink>
      </div>
    </form>
  );
}
