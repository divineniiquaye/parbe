"use client";

import { useRouter } from "next/navigation";
import { useCallback, useEffect, useState } from "react";

import { GHANA_PHONE_MESSAGE, GHANA_PREFIXES, smsCodeNumber } from "@/features/auth";
import { authClient } from "@/lib/auth-client";
import {
  Button,
  Card,
  Field,
  FieldLabel,
  Input,
  MonoLabel,
  OtpInput,
  PhoneInput,
  SectionHeading,
} from "@superhost/ui";
import { formatPhone } from "@superhost/validation";

interface AuthError {
  code?: string;
  status?: number;
  message?: string;
}

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

function codeError(error: AuthError, verify: boolean): string {
  if (error.status === 429 || error.code === "TOO_MANY_ATTEMPTS") {
    return "Too many tries. Wait a minute, then try again.";
  }
  if (error.code === "INVALID_OTP" || error.code === "OTP_EXPIRED") {
    return "That code is wrong or has expired. Send a new one.";
  }
  if (error.message?.toLowerCase().includes("already in use")) {
    return "That email is already on another account.";
  }
  return verify
    ? "We could not save that. Try again in a moment."
    : "We could not send a code. Check the details and try again.";
}

function EmailContact({ email, verified }: { email: string | null; verified: boolean }) {
  const router = useRouter();
  const [editing, setEditing] = useState(false);
  const [step, setStep] = useState<"request" | "verify">("request");
  const [newEmail, setNewEmail] = useState("");
  const [code, setCode] = useState("");
  const [failure, setFailure] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [pending, setPending] = useState(false);

  const start = useCallback(() => {
    setEditing(true);
    setStep("request");
    setNewEmail("");
    setCode("");
    setFailure(null);
    setNotice(null);
  }, []);

  const cancel = useCallback(() => {
    setEditing(false);
    setFailure(null);
  }, []);

  const backToRequest = useCallback(() => {
    setStep("request");
    setFailure(null);
  }, []);

  const onEmailChange = useCallback((event: React.ChangeEvent<HTMLInputElement>) => {
    setNewEmail(event.target.value);
    setFailure(null);
  }, []);

  const request = useCallback(
    async (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const value = newEmail.trim().toLowerCase();
      if (!EMAIL.test(value) || value.length > 254) {
        setFailure("Enter an email address, such as you@example.com.");
        return;
      }
      if (value === email?.toLowerCase()) {
        setFailure("That is already your email.");
        return;
      }
      setPending(true);
      setFailure(null);
      const { error } = await authClient.emailOtp.requestEmailChange({ newEmail: value });
      setPending(false);
      if (error) {
        setFailure(codeError(error, false));
        return;
      }
      setNewEmail(value);
      setCode("");
      setStep("verify");
    },
    [email, newEmail],
  );

  const verify = useCallback(
    async (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      if (!/^\d{6}$/.test(code)) {
        setFailure("Enter the six-digit code.");
        return;
      }
      setPending(true);
      setFailure(null);
      const { error } = await authClient.emailOtp.changeEmail({ newEmail, otp: code });
      setPending(false);
      if (error) {
        setFailure(codeError(error, true));
        return;
      }
      setEditing(false);
      setNotice("Email saved. It is verified.");
      router.refresh();
    },
    [code, newEmail, router],
  );

  return (
    <div className="flex min-w-0 flex-col gap-3">
      <MonoLabel>Email</MonoLabel>
      <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
        <p className="m-0 font-sans text-body text-ink">{email ?? "No email set"}</p>
        <span className="font-mono text-caption uppercase text-slate">
          {verified ? "Verified" : "Not verified"}
        </span>
      </div>
      <p className="m-0 font-sans text-body-sm text-slate">
        Booking updates and sign-in codes go here. A new address is saved only after its code is
        verified.
      </p>

      {editing ? (
        step === "request" ? (
          <form noValidate onSubmit={request} className="flex flex-col gap-3">
            <Field invalid={Boolean(failure)}>
              <FieldLabel htmlFor="new-email">{email ? "New email" : "Email address"}</FieldLabel>
              <Input
                id="new-email"
                type="email"
                inputMode="email"
                autoComplete="email"
                value={newEmail}
                onChange={onEmailChange}
              />
            </Field>
            <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
              {failure}
            </div>
            <div className="flex flex-wrap gap-2">
              <Button type="submit" size="sm" loading={pending}>
                Send code
              </Button>
              <Button type="button" variant="ghost" size="sm" onClick={cancel}>
                Cancel
              </Button>
            </div>
          </form>
        ) : (
          <form noValidate onSubmit={verify} className="flex flex-col gap-3">
            <div className="flex flex-col gap-2">
              <span className="font-sans text-body-sm font-medium text-ink">Six-digit code</span>
              <OtpInput
                value={code}
                onChange={setCode}
                label="Six-digit code"
                describedBy="new-email-hint"
                invalid={Boolean(failure)}
                disabled={pending}
                autoFocusOnMount
              />
              <p id="new-email-hint" className="m-0 font-sans text-body-sm text-slate">
                Sent to {newEmail}. It expires in five minutes.
              </p>
            </div>
            <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
              {failure}
            </div>
            <div className="flex flex-wrap gap-2">
              <Button type="submit" size="sm" loading={pending}>
                Save email
              </Button>
              <Button type="button" variant="ghost" size="sm" onClick={backToRequest}>
                Use a different email
              </Button>
            </div>
          </form>
        )
      ) : (
        <div className="flex flex-wrap items-center gap-2">
          <Button type="button" variant="ghost" size="sm" onClick={start}>
            {email ? "Change email" : "Add email"}
          </Button>
          {notice ? (
            <p role="status" className="m-0 font-sans text-body-sm text-slate">
              {notice}
            </p>
          ) : null}
        </div>
      )}
    </div>
  );
}

function PhoneContact({ phone, verified }: { phone: string | null; verified: boolean }) {
  const router = useRouter();
  const [editing, setEditing] = useState(false);
  const [step, setStep] = useState<"request" | "verify">("request");
  const [next, setNext] = useState("");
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
    setNext("");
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
    setFailure(null);
  }, []);

  const clearFailure = useCallback(() => setFailure(null), []);

  // A code goes only to a Ghana mobile; the check runs before the call, so a refused number sends nothing.
  const request = useCallback(
    async (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const parsed = smsCodeNumber(new FormData(event.currentTarget).get("phone"));
      if (!parsed) {
        setFailure(GHANA_PHONE_MESSAGE);
        return;
      }
      if (parsed === phone) {
        setFailure("That is already your number.");
        return;
      }
      setPending(true);
      setFailure(null);
      const { error } = await authClient.phoneNumber.sendOtp({ phoneNumber: parsed });
      setPending(false);
      if (error) {
        setFailure(codeError(error, false));
        return;
      }
      setNext(parsed);
      setCode("");
      setStep("verify");
      setSeconds(30);
    },
    [phone],
  );

  const verify = useCallback(
    async (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      if (!/^\d{6}$/.test(code)) {
        setFailure("Enter the six-digit code.");
        return;
      }
      setPending(true);
      setFailure(null);
      const { error } = await authClient.phoneNumber.verify({
        phoneNumber: next,
        code,
        updatePhoneNumber: true,
      });
      setPending(false);
      if (error) {
        setFailure(
          error.code === "PHONE_NUMBER_EXIST"
            ? "That number is already on another account."
            : codeError(error, true),
        );
        return;
      }
      setEditing(false);
      setNotice("Phone saved. It is verified.");
      router.refresh();
    },
    [code, next, router],
  );

  const resend = useCallback(async () => {
    if (seconds > 0 || pending) return;
    setPending(true);
    setFailure(null);
    const { error } = await authClient.phoneNumber.sendOtp({ phoneNumber: next });
    setPending(false);
    if (error) {
      setFailure(codeError(error, false));
      return;
    }
    setSeconds(30);
  }, [next, pending, seconds]);

  return (
    <div className="flex min-w-0 flex-col gap-3">
      <MonoLabel>Phone</MonoLabel>
      <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
        <p className="m-0 font-sans text-body text-ink">
          {phone ? formatPhone(phone) : "No phone set"}
        </p>
        <span className="font-mono text-caption uppercase text-slate">
          {verified ? "Verified" : "Not verified"}
        </span>
      </div>
      <p className="m-0 font-sans text-body-sm text-slate">
        We text booking updates and sign-in codes here. A new number is saved only after its code is
        verified.
      </p>

      {editing ? (
        step === "request" ? (
          <form noValidate onSubmit={request} className="flex flex-col gap-3">
            <PhoneInput
              id="new-phone"
              name="phone"
              label={phone ? "New phone number" : "Phone number"}
              required
              allowedPrefixes={GHANA_PREFIXES}
              countryRuleMessage={GHANA_PHONE_MESSAGE}
              error={failure}
              describedBy="new-phone-note"
              onChange={clearFailure}
              disabled={pending}
            />
            <p id="new-phone-note" className="m-0 font-sans text-body-sm text-slate">
              Ghana numbers only.
            </p>
            <div className="flex flex-wrap gap-2">
              <Button type="submit" size="sm" loading={pending}>
                Send code
              </Button>
              <Button type="button" variant="ghost" size="sm" onClick={cancel}>
                Cancel
              </Button>
            </div>
          </form>
        ) : (
          <form noValidate onSubmit={verify} className="flex flex-col gap-3">
            <div className="flex flex-col gap-2">
              <span className="font-sans text-body-sm font-medium text-ink">Six-digit code</span>
              <OtpInput
                value={code}
                onChange={setCode}
                label="Six-digit code"
                describedBy="new-phone-hint"
                invalid={Boolean(failure)}
                disabled={pending}
                autoFocusOnMount
              />
              <p id="new-phone-hint" className="m-0 font-sans text-body-sm text-slate">
                Sent to {formatPhone(next)}. It expires in five minutes.
              </p>
            </div>
            <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
              {failure}
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <Button type="submit" size="sm" loading={pending}>
                Save phone
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={resend}
                disabled={seconds > 0 || pending}
              >
                {seconds > 0 ? `Send a new code in ${seconds} s` : "Send a new code"}
              </Button>
              <Button type="button" variant="ghost" size="sm" onClick={backToRequest}>
                Use a different number
              </Button>
            </div>
          </form>
        )
      ) : (
        <div className="flex flex-wrap items-center gap-2">
          <Button type="button" variant="ghost" size="sm" onClick={start}>
            {phone ? "Change phone" : "Add phone"}
          </Button>
          {notice ? (
            <p role="status" className="m-0 font-sans text-body-sm text-slate">
              {notice}
            </p>
          ) : null}
        </div>
      )}
    </div>
  );
}

export function ContactDetails({
  email,
  emailVerified,
  phone,
  phoneVerified,
}: {
  email: string | null;
  emailVerified: boolean;
  phone: string | null;
  phoneVerified: boolean;
}) {
  return (
    <Card size="sm" className="@container flex min-w-0 flex-col gap-6">
      <div className="flex flex-col gap-1">
        <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
          Your details
        </SectionHeading>
        <p className="m-0 font-sans text-body-sm text-slate">
          Staff sign in with a password, a code by SMS, or both. Add whichever contact is missing so
          you do not lose access.
        </p>
      </div>
      <div className="grid grid-cols-1 gap-6 @md:grid-cols-2">
        <EmailContact email={email} verified={emailVerified} />
        <PhoneContact phone={phone} verified={phoneVerified} />
      </div>
    </Card>
  );
}
