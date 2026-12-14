"use client";

import { startTransition, useActionState, useCallback, useEffect, useState } from "react";

import type { ActionResult } from "@/lib/action-result";
import { Button, OtpInput } from "@superhost/ui";

import { resendDeviceCodeAction, verifyDeviceCodeAction } from "../actions";
import type { CodeStep } from "../device-code";

const RESEND_SECONDS = 60;

export function DeviceCodeStep({
  initial,
  next,
  onStartOver,
}: {
  initial: CodeStep;
  next: string;
  onStartOver: () => void;
}) {
  const [code, setCode] = useState("");
  const [step, setStep] = useState(initial);
  const [seconds, setSeconds] = useState(RESEND_SECONDS);
  const [resending, setResending] = useState(false);
  const [resendFailure, setResendFailure] = useState<string | null>(null);
  const [verifyState, verifyAction, verifying] = useActionState<ActionResult | null, FormData>(
    verifyDeviceCodeAction,
    null,
  );

  useEffect(() => {
    if (seconds <= 0) return;
    const timer = setTimeout(() => setSeconds((value) => value - 1), 1000);
    return () => clearTimeout(timer);
  }, [seconds]);

  const failure = verifyState && !verifyState.ok ? verifyState.error : null;
  const where = step.channel === "sms" ? "by SMS" : "by email";

  const verify = useCallback(
    (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      if (!/^\d{6}$/.test(code)) return;
      const data = new FormData();
      data.set("code", code);
      data.set("next", next);
      startTransition(() => verifyAction(data));
    },
    [code, next, verifyAction],
  );

  // A direct call from the click: the answer is read here, so no effect mirrors it into state.
  const resend = useCallback(async () => {
    if (seconds > 0 || resending) return;
    setResending(true);
    setResendFailure(null);
    const result = await resendDeviceCodeAction();
    setResending(false);
    if (!result.ok) {
      setResendFailure(result.error);
      return;
    }
    setStep(result.data);
    setCode("");
    setSeconds(RESEND_SECONDS);
  }, [resending, seconds]);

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

      <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
        {failure ?? resendFailure}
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
          disabled={seconds > 0 || resending}
          loading={resending}
        >
          {seconds > 0 ? `Send a new code in ${seconds} s` : "Send a new code"}
        </Button>
        <button
          type="button"
          onClick={onStartOver}
          className="inline-flex min-h-11 items-center font-sans text-body-sm text-slate underline underline-offset-4"
        >
          Start again
        </button>
      </div>
    </form>
  );
}
