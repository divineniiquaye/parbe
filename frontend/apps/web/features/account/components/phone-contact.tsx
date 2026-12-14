"use client";

import { useRouter } from "next/navigation";
import { useCallback, useEffect, useState } from "react";

import { Button, MonoLabel, OtpInput, PhoneInput, type PhoneInputChange, Tag } from "@superhost/ui";
import { formatPhone } from "@superhost/validation";

import { authClient } from "../../../lib/auth-client";
import { ACCOUNT_PREFIXES, accountMobile, GHANA_MOBILE_MESSAGE } from "../phone-rules";

/*
 * The phone on the account (UX-04, mirrors the admin's PhoneContact). A number is added or changed
 * only after a six-digit SMS code to it is verified. The code is asked for and checked with the
 * phone-number plugin; `updatePhoneNumber` writes the number onto the signed-in account and never
 * signs anyone in, and it refuses a number that is already on an account. The next page load reads
 * the verified number from `GET /v1/guest/me`.
 */

const RESEND_SECONDS = 60;

interface AuthFault {
  status?: number;
  code?: string;
}

function faultOf(value: unknown): AuthFault {
  if (typeof value !== "object" || value === null) return {};
  const record = value as Record<string, unknown>;
  return {
    status: typeof record.status === "number" ? record.status : undefined,
    code: typeof record.code === "string" ? record.code : undefined,
  };
}

function sendFailure(value: unknown): string {
  const { status, code } = faultOf(value);
  if (status === 429) return "Too many tries. Wait a minute, then try again.";
  if (status === 503) return "We cannot send codes right now. Contact us for help.";
  if (code === "INVALID_PHONE_NUMBER") return GHANA_MOBILE_MESSAGE;
  return "The code could not be sent. Try again in a moment.";
}

function saveFailure(value: unknown): string {
  const { status, code } = faultOf(value);
  if (code === "INVALID_OTP") return "That code is wrong. Check the six digits and try again.";
  if (code === "OTP_EXPIRED") return "That code has expired. Send a new one.";
  if (code === "TOO_MANY_ATTEMPTS") return "Too many wrong codes. Send a new code and try again.";
  if (code === "PHONE_NUMBER_EXIST") return "That number is already on another account.";
  if (status === 429) return "Too many tries. Wait a minute, then try again.";
  if (status === 401) return "Your session has ended. Sign in again.";
  return "We could not save that number. Try again in a moment.";
}

export function PhoneContact({ phone, verified }: { phone: string | null; verified: boolean }) {
  const router = useRouter();
  const [editing, setEditing] = useState(false);
  const [step, setStep] = useState<"request" | "verify">("request");
  const [reading, setReading] = useState<PhoneInputChange>({
    e164: null,
    country: "GH",
    valid: true,
  });
  const [target, setTarget] = useState("");
  const [code, setCode] = useState("");
  const [failure, setFailure] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [pending, setPending] = useState(false);
  const [seconds, setSeconds] = useState(0);

  useEffect(() => {
    if (seconds <= 0) return;
    const timer = setTimeout(() => setSeconds((value) => value - 1), 1000);
    return () => clearTimeout(timer);
  }, [seconds]);

  const start = useCallback(() => {
    setEditing(true);
    setStep("request");
    setReading({ e164: null, country: "GH", valid: true });
    setTarget("");
    setCode("");
    setFailure(null);
    setNotice(null);
    setSeconds(0);
  }, []);

  const cancel = useCallback(() => {
    setEditing(false);
    setFailure(null);
  }, []);

  const backToRequest = useCallback(() => {
    setStep("request");
    setCode("");
    setFailure(null);
    setSeconds(0);
  }, []);

  const onPhoneChange = useCallback((value: PhoneInputChange) => {
    setReading(value);
    setFailure(null);
  }, []);

  const request = useCallback(
    async (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      if (reading.e164 === null && reading.valid) {
        setFailure("Enter a phone number.");
        return;
      }
      const e164 = accountMobile(reading.e164);
      if (!e164) {
        setFailure(GHANA_MOBILE_MESSAGE);
        return;
      }
      if (e164 === phone) {
        setFailure("That is already your number.");
        return;
      }
      setPending(true);
      setFailure(null);
      const { error } = await authClient.phoneNumber.sendOtp({ phoneNumber: e164 });
      setPending(false);
      if (error) {
        setFailure(sendFailure(error));
        return;
      }
      setTarget(e164);
      setCode("");
      setStep("verify");
      setSeconds(RESEND_SECONDS);
    },
    [phone, reading],
  );

  const verify = useCallback(
    async (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      if (!/^\d{6}$/.test(code)) {
        setFailure("Enter all six digits.");
        return;
      }
      setPending(true);
      setFailure(null);
      const { error } = await authClient.phoneNumber.verify({
        phoneNumber: target,
        code,
        updatePhoneNumber: true,
      });
      setPending(false);
      if (error) {
        setFailure(saveFailure(error));
        return;
      }
      setEditing(false);
      setNotice("Phone saved. It is verified.");
      router.refresh();
    },
    [code, router, target],
  );

  const resend = useCallback(async () => {
    if (seconds > 0 || pending) return;
    setPending(true);
    setFailure(null);
    const { error } = await authClient.phoneNumber.sendOtp({ phoneNumber: target });
    setPending(false);
    if (error) {
      setFailure(sendFailure(error));
      return;
    }
    setCode("");
    setSeconds(RESEND_SECONDS);
  }, [pending, seconds, target]);

  const failureLine = (
    <p
      aria-live="polite"
      className={
        failure
          ? "m-0 min-h-5 font-sans text-body-sm text-danger"
          : "m-0 min-h-5 font-sans text-body-sm text-slate"
      }
    >
      {failure ?? ""}
    </p>
  );

  return (
    <div className="flex flex-col gap-1">
      <dt>
        <MonoLabel>Phone</MonoLabel>
      </dt>
      <dd className="m-0 flex flex-col gap-4">
        <div className="flex flex-wrap items-center gap-3">
          {phone ? (
            <span className="font-mono text-body text-ink">{formatPhone(phone)}</span>
          ) : (
            <span className="font-sans text-body text-slate">None</span>
          )}
          {phone ? (
            <Tag className={verified ? undefined : "bg-mist text-slate"}>
              {verified ? "Verified" : "Not verified"}
            </Tag>
          ) : null}
        </div>

        {editing && step === "request" ? (
          <form noValidate onSubmit={request} className="flex flex-col gap-4">
            <div className="flex flex-col gap-2">
              <PhoneInput
                id="account-phone"
                name="phone"
                label={verified ? "New mobile number" : "Mobile number"}
                allowedPrefixes={ACCOUNT_PREFIXES}
                countryRuleMessage={GHANA_MOBILE_MESSAGE}
                error={failure}
                describedBy="account-phone-hint"
                onChange={onPhoneChange}
              />
              <p id="account-phone-hint" className="m-0 font-sans text-body-sm text-slate">
                We send the code by SMS to Ghana numbers only. Enter one that starts 02 or 05.
              </p>
            </div>
            <div className="flex flex-wrap gap-2">
              <Button type="submit" loading={pending}>
                Send code
              </Button>
              <Button type="button" variant="ghost" onClick={cancel}>
                Cancel
              </Button>
            </div>
          </form>
        ) : null}

        {editing && step === "verify" ? (
          <form noValidate onSubmit={verify} className="flex flex-col gap-4">
            <div className="flex flex-col gap-2">
              <span className="font-sans text-body-sm font-medium text-ink">Six-digit code</span>
              <OtpInput
                value={code}
                onChange={setCode}
                label="Six-digit code"
                describedBy="phone-save-hint"
                invalid={Boolean(failure)}
                disabled={pending}
                autoFocusOnMount
              />
              <p id="phone-save-hint" className="m-0 font-sans text-body-sm text-slate">
                Sent by SMS to {formatPhone(target)}. It expires in five minutes.
              </p>
            </div>
            {failureLine}
            <div className="flex flex-wrap gap-2">
              <Button type="submit" loading={pending}>
                Save phone
              </Button>
              <Button
                type="button"
                variant="ghost"
                onClick={resend}
                disabled={seconds > 0 || pending}
              >
                {seconds > 0 ? `Send a new code in ${seconds} s` : "Send a new code"}
              </Button>
              <Button type="button" variant="ghost" onClick={backToRequest}>
                Use a different number
              </Button>
            </div>
          </form>
        ) : null}

        {editing ? null : (
          <div className="flex flex-col gap-2">
            <div>
              <Button type="button" variant="ghost" onClick={start}>
                {verified ? "Change phone" : "Add phone"}
              </Button>
            </div>
            <p role="status" className="m-0 font-sans text-body-sm text-slate">
              {notice ?? ""}
            </p>
          </div>
        )}
      </dd>
    </div>
  );
}
