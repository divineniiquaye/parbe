"use client";

import { useRouter } from "next/navigation";
import { type FormEvent, useCallback, useState } from "react";

import { Button, OtpInput, PhoneInput, type PhoneInputChange } from "@superhost/ui";
import { formatPhone } from "@superhost/validation";

import { authClient } from "../../../lib/auth-client";
import { type AuthFailure, describeAuthError } from "../errors";
import { phoneSubmitMessage, smsCodeNumber, smsCountryMessage } from "../phone-rules";
import { verifyCodeSchema } from "../schema";
import { useCountdown } from "../use-countdown";
import { FormMessage } from "./form-message";
import { ResendCode } from "./resend-code";

/*
 * Phone codes (design-tokens.md §6 and §9.4, providers.md §4.1, api.md §32.10). The number is typed
 * in the shared PhoneInput, which accepts only the calling codes in `smsCountries`. The form checks
 * again on submit, so a refused number sends nothing; the code goes only to an E.164 number that is
 * on the list (and, for Ghana, a mobile). Verifying a number that has no account creates one
 * (Better Auth `signUpOnVerification`), so the same panel signs in and signs up.
 */
export function PhoneCodeForm({
  mode,
  next,
  smsCountries,
  onUseEmail,
}: {
  mode: "sign-in" | "sign-up";
  next: string;
  smsCountries: string[];
  onUseEmail?: () => void;
}) {
  const router = useRouter();
  const [reading, setReading] = useState<PhoneInputChange>({
    e164: null,
    country: "GH",
    valid: true,
  });
  const [refusal, setRefusal] = useState<string | null>(null);
  const [step, setStep] = useState<"phone" | "code">("phone");
  const [phone, setPhone] = useState("");
  const [code, setCode] = useState("");
  const [codeError, setCodeError] = useState<string | null>(null);
  const [failure, setFailure] = useState<AuthFailure | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [sending, setSending] = useState(false);
  const [verifying, setVerifying] = useState(false);
  const { seconds: resendSeconds, start: startResend } = useCountdown();
  const { seconds: retrySeconds, start: startRetry, running: retryRunning } = useCountdown();

  const ruleMessage = smsCountryMessage(smsCountries);

  const onPhoneChange = useCallback((value: PhoneInputChange) => {
    setReading(value);
    setRefusal(null);
  }, []);

  const fail = useCallback(
    (error: unknown, flow: "sms-code" | "verify-code") => {
      const described = describeAuthError(error, flow);
      setFailure(described);
      if (described.retrySeconds) startRetry(described.retrySeconds);
    },
    [startRetry],
  );

  const sendCode = useCallback(
    async (target: string): Promise<boolean> => {
      setSending(true);
      setFailure(null);
      setNotice(null);
      const { error } = await authClient.phoneNumber.sendOtp({ phoneNumber: target });
      setSending(false);
      if (error) {
        fail(error, "sms-code");
        return false;
      }
      startResend(30);
      setNotice("A six-digit code is on its way by SMS. It expires in five minutes.");
      return true;
    },
    [fail, startResend],
  );

  // The refusal is decided here, before any auth call: a number outside the list or a landline
  // gets its sentence and no request is made.
  const requestCode = useCallback(
    async (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      // The typed text decides the country rule: a typed +44 is not reported with its own country.
      const typed = event.currentTarget.querySelector<HTMLInputElement>('input[type="tel"]');
      const problem = phoneSubmitMessage(typed?.value ?? "", reading, smsCountries);
      const target = smsCodeNumber(reading.e164, smsCountries);
      if (problem !== null || target === null) {
        setRefusal(problem ?? ruleMessage);
        return;
      }
      if (!(await sendCode(target))) return;
      setPhone(target);
      setCode("");
      setCodeError(null);
      setStep("code");
    },
    [reading, ruleMessage, sendCode, smsCountries],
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
    const { error } = await authClient.phoneNumber.verify({ phoneNumber: phone, code });
    setVerifying(false);
    if (error) {
      fail(error, "verify-code");
      return;
    }
    router.replace(next);
    router.refresh();
  }, [code, fail, next, phone, router]);

  const submitCode = useCallback(
    (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      void verifyCode();
    },
    [verifyCode],
  );

  const resendNow = useCallback(() => {
    void sendCode(phone);
  }, [phone, sendCode]);

  const editNumber = useCallback(() => {
    setStep("phone");
    setFailure(null);
    setNotice(null);
    setCode("");
    setCodeError(null);
    startResend(0);
  }, [startResend]);

  if (step === "code") {
    return (
      <form noValidate method="post" onSubmit={submitCode} className="flex flex-col gap-5">
        <div className="flex flex-col gap-2">
          <span className="font-sans text-body-sm font-medium text-ink">Six-digit code</span>
          <OtpInput
            value={code}
            onChange={setCode}
            label="Six-digit code"
            describedBy="phone-code-hint"
            invalid={Boolean(failure) || Boolean(codeError)}
            disabled={verifying}
            autoFocusOnMount
          />
          <p id="phone-code-hint" className="m-0 font-sans text-body-sm text-slate">
            Sent by SMS to {formatPhone(phone)}. It expires in five minutes.
          </p>
        </div>

        <FormMessage
          message={failure?.message ?? codeError ?? notice}
          tone={failure || codeError ? "error" : "notice"}
        />

        <Button type="submit" loading={verifying} disabled={retryRunning} className="w-full">
          {retryRunning ? `Try again in ${retrySeconds} s` : "Continue"}
        </Button>

        <div className="flex flex-col gap-2 border-t border-mortar pt-4">
          <ResendCode seconds={resendSeconds} pending={sending} onResend={resendNow} />
          <button
            type="button"
            onClick={editNumber}
            className="inline-flex min-h-11 w-fit items-center font-sans text-body-sm text-slate underline underline-offset-4"
          >
            Use a different number
          </button>
        </div>
      </form>
    );
  }

  const ruleRefused = refusal !== null && refusal === ruleMessage;

  return (
    <form noValidate method="post" onSubmit={requestCode} className="flex flex-col gap-5">
      <div className="flex flex-col gap-2">
        <PhoneInput
          id="phone-number"
          name="phone"
          label="Mobile number"
          defaultCountry="GH"
          allowedPrefixes={smsCountries}
          countryRuleMessage={ruleMessage}
          error={refusal}
          describedBy="phone-code-hint"
          onChange={onPhoneChange}
          disabled={sending}
        />
        <p id="phone-code-hint" className="m-0 font-sans text-body-sm text-slate">
          {mode === "sign-up"
            ? "A code by SMS creates your account. You can add your name afterwards."
            : "A new number creates an account."}
        </p>
      </div>

      <FormMessage message={failure?.message ?? null} />

      {ruleRefused && onUseEmail ? (
        <button
          type="button"
          onClick={onUseEmail}
          className="inline-flex min-h-11 w-fit items-center font-sans text-body-sm font-medium text-ink underline underline-offset-4"
        >
          Use an email code instead
        </button>
      ) : null}

      <Button type="submit" loading={sending} disabled={retryRunning} className="w-full">
        {retryRunning ? `Try again in ${retrySeconds} s` : "Send me a code"}
      </Button>
    </form>
  );
}
