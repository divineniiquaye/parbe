"use client";

import { useRouter } from "next/navigation";
import { useCallback, useState } from "react";

import { Button, OtpInput } from "@superhost/ui";

import { authClient } from "../../../lib/auth-client";
import { type CodeStep, codeStepFrom } from "../device-code";
import { type AuthFailure, describeAuthError, deviceCodeFailure } from "../errors";
import { useCountdown } from "../use-countdown";
import { FormMessage } from "./form-message";
import { ResendCode } from "./resend-code";

const RESEND_SECONDS = 60;

/*
 * The second step of a password sign-in from a new device (SEC-02). The code went to the verified email,
 * or to the verified Ghana mobile; the auth host names where and never the code. Both calls go through
 * the same-origin auth client, like the password step. "Start again" returns to the password step.
 */
export function DeviceCodeForm({
  initial,
  next,
  onStartOver,
}: {
  initial: CodeStep;
  next: string;
  onStartOver: () => void;
}) {
  const router = useRouter();
  const [step, setStep] = useState(initial);
  const [code, setCode] = useState("");
  const [failure, setFailure] = useState<AuthFailure | null>(null);
  const [verifying, setVerifying] = useState(false);
  const [sending, setSending] = useState(false);
  const countdown = useCountdown(RESEND_SECONDS);
  const { start } = countdown;

  const verify = useCallback(
    async (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      if (!/^\d{6}$/.test(code)) {
        setFailure({ message: "Enter all six digits." });
        return;
      }
      setVerifying(true);
      setFailure(null);
      const { error } = await authClient.$fetch("/device-code/verify", {
        method: "POST",
        body: { code },
      });
      setVerifying(false);
      if (error) {
        setFailure(deviceCodeFailure(error) ?? describeAuthError(error, "verify-code"));
        return;
      }
      router.replace(next);
      router.refresh();
    },
    [code, next, router],
  );

  const resend = useCallback(async () => {
    setSending(true);
    setFailure(null);
    const { data, error } = await authClient.$fetch("/device-code/resend", { method: "POST" });
    setSending(false);
    if (error) {
      setFailure(deviceCodeFailure(error) ?? describeAuthError(error, "verify-code"));
      return;
    }
    const fresh = codeStepFrom(data, false);
    if (!fresh) {
      setFailure({ message: "A new code could not be sent. Try again in a moment." });
      return;
    }
    setStep(fresh);
    setCode("");
    start(RESEND_SECONDS);
  }, [start]);

  const where = step.channel === "sms" ? "by SMS" : "by email";

  return (
    <form noValidate method="post" onSubmit={verify} className="flex flex-col gap-5">
      <div className="flex flex-col gap-2">
        <span className="font-sans text-body-sm font-medium text-ink">Six-digit code</span>
        <OtpInput
          value={code}
          onChange={setCode}
          label="Six-digit code"
          describedBy="device-code-hint"
          invalid={Boolean(failure)}
          disabled={verifying}
          autoFocusOnMount
        />
        <p id="device-code-hint" className="m-0 font-sans text-body-sm text-slate">
          This browser is new to us. We sent a code {where} to {step.maskedTo}. It expires in five
          minutes.
        </p>
      </div>

      <FormMessage message={failure?.message ?? null} />

      <Button type="submit" loading={verifying} className="w-full">
        Verify and sign in
      </Button>

      <div className="flex flex-wrap items-center justify-between gap-3 border-t border-mortar pt-4">
        <ResendCode seconds={countdown.seconds} pending={sending} onResend={resend} />
        <Button type="button" variant="link" size="sm" onClick={onStartOver}>
          Start again
        </Button>
      </div>
    </form>
  );
}
