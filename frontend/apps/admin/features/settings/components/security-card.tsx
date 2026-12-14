"use client";

import { useCallback, useId, useState, useTransition } from "react";

import { Card, SectionHeading, Switch } from "@superhost/ui";

import { setDeviceCodeAction } from "../security-actions";

/*
 * Security (SEC-02). The switch asks for a six-digit code on a password sign-in from a browser we do
 * not know. Email and phone code sign-ins are not asked again. Until the switch is on, staff see a
 * recommendation here (and a notice on the dashboard); nothing is blocked.
 */
export function SecurityCard({ enabled }: { enabled: boolean }) {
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
    <Card size="sm" className="@container flex min-w-0 flex-col gap-6">
      <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
        Security
      </SectionHeading>

      <div className="flex items-start justify-between gap-4">
        <div className="flex min-w-0 flex-col gap-1">
          <span id={labelId} className="font-sans text-body font-medium text-ink">
            Ask for a code on new devices
          </span>
          <p id={descriptionId} className="m-0 max-w-[60ch] font-sans text-body-sm text-slate">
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

      {on ? null : (
        <p className="m-0 max-w-[60ch] rounded-btn-sm border border-mortar p-4 font-sans text-body-sm text-ink">
          We recommend turning this on for every staff account. It protects your portal account if
          someone else ever learns your password. Nothing is blocked while it is off.
        </p>
      )}

      <p aria-live="polite" className="m-0 min-h-5 font-sans text-body-sm text-slate empty:hidden">
        {message}
      </p>
    </Card>
  );
}
