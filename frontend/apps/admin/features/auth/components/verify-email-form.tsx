"use client";

import Link from "next/link";
import { useActionState, useEffect, useState } from "react";

import type { ActionResult } from "@/lib/action-result";
import { Button, OtpInput } from "@superhost/ui";

import { resendCodeAction, verifyEmailAction } from "../actions";

export function VerifyEmailForm({ email, next }: { email: string; next: string }) {
  const [code, setCode] = useState("");
  const [seconds, setSeconds] = useState(0);
  const [state, formAction, pending] = useActionState<ActionResult | null, FormData>(
    verifyEmailAction,
    null,
  );
  const [resend, resendAction, resendPending] = useActionState<
    ActionResult<{ message: string }> | null,
    FormData
  >(async (previous, formData) => {
    const result = await resendCodeAction(previous, formData);
    if (result.ok) setSeconds(30);
    return result;
  }, null);

  useEffect(() => {
    if (seconds <= 0) return;
    const timer = setTimeout(() => setSeconds((current) => (current > 0 ? current - 1 : 0)), 1000);
    return () => clearTimeout(timer);
  }, [seconds]);

  const fieldError = state && !state.ok ? state.fields?.code : undefined;
  const serverError = state && !state.ok && !state.fields ? state.error : null;
  const complete = /^\d{6}$/.test(code);

  return (
    <div className="flex flex-col gap-6">
      <form action={formAction} noValidate className="flex flex-col gap-5">
        <input type="hidden" name="email" value={email} />
        <input type="hidden" name="next" value={next} />
        <input type="hidden" name="code" value={code} />
        <div className="flex flex-col gap-2">
          <span className="font-sans text-body-sm font-medium text-ink">Six-digit code</span>
          <OtpInput
            value={code}
            onChange={setCode}
            label="Six-digit code"
            describedBy="verify-code-hint"
            invalid={Boolean(fieldError) || Boolean(serverError)}
            disabled={pending}
            autoFocusOnMount
          />
          <p id="verify-code-hint" className="m-0 font-sans text-body-sm text-slate">
            Sent to {email}. It expires in five minutes.
          </p>
          {fieldError ? (
            <p className="m-0 font-sans text-body-sm text-danger">{fieldError}</p>
          ) : null}
        </div>

        <div aria-live="polite" className="font-sans text-body-sm text-danger empty:hidden">
          {serverError}
        </div>

        <Button type="submit" loading={pending} disabled={!complete} className="w-full">
          Verify and continue
        </Button>
      </form>

      <form action={resendAction} className="flex flex-col gap-2 border-t border-mortar pt-4">
        <input type="hidden" name="email" value={email} />
        <input type="hidden" name="next" value={next} />
        <Button
          type="submit"
          variant="ghost"
          size="sm"
          loading={resendPending}
          disabled={seconds > 0}
        >
          {seconds > 0 ? `Send a new code in ${seconds}s` : "Send a new code"}
        </Button>
        <p aria-live="polite" className="m-0 min-h-4 font-sans text-body-sm text-slate">
          {resend?.ok ? resend.data.message : null}
          {resend && !resend.ok ? resend.error : null}
        </p>
      </form>

      <p className="m-0 font-sans text-body-sm text-slate">
        Remembered your password?{" "}
        <Link
          href="/sign-in"
          className="inline-flex min-h-11 items-center font-medium text-ink underline underline-offset-4"
        >
          Back to sign in
        </Link>
      </p>
    </div>
  );
}
