"use client";

import { useCallback, useId, useState, useTransition } from "react";

import { Card, Switch } from "@superhost/ui";

import { setDeviceCodeAction } from "../device-code-actions";

/*
 * Sign-in code for new devices (SEC-02). The switch asks for a six-digit code on a password sign-in
 * from a browser we do not know. Email and phone code sign-ins are not asked again, and turning it off
 * signs no one out. Admin settings show the same switch: it is one setting per person.
 */
export function DeviceCodeCard({ enabled }: { enabled: boolean }) {
  const [on, setOn] = useState(enabled);
  const [message, setMessage] = useState<string | null>(null);
  const [pending, startTransition] = useTransition();
  const labelId = useId();
  const descriptionId = useId();

  const change = useCallback(
    (next: boolean) => {
      const previous = on;
      setOn(next);
      setMessage(null);
      startTransition(async () => {
        const result = await setDeviceCodeAction(next);
        if (!result.ok) {
          setOn(previous);
          setMessage(result.error);
          return;
        }
        setMessage(
          next
            ? "On. Your next password sign-in from a new browser asks for a code."
            : "Off. No one was signed out.",
        );
      });
    },
    [on],
  );

  return (
    <Card className="flex flex-col gap-5">
      <h2 className="m-0 font-sans text-subheading font-medium text-ink">Sign-in security</h2>

      <div className="flex items-start justify-between gap-4">
        <div className="flex min-w-0 flex-col gap-1">
          <span id={labelId} className="font-sans text-body font-medium text-ink">
            Ask for a code on new devices
          </span>
          <p id={descriptionId} className="m-0 max-w-[56ch] font-sans text-body-sm text-slate">
            When you sign in with a password from a browser we do not know, we send a six-digit code
            to your verified email, or to your Ghana mobile when your email is not usable. A browser
            you confirm stays trusted for 30 days. Email and phone code sign-ins do not ask again.
            Turning this off signs no one out.
          </p>
        </div>
        <Switch
          checked={on}
          onCheckedChange={change}
          disabled={pending}
          aria-labelledby={labelId}
          aria-describedby={descriptionId}
        />
      </div>

      <p aria-live="polite" className="m-0 min-h-5 font-sans text-body-sm text-slate empty:hidden">
        {message}
      </p>
    </Card>
  );
}
