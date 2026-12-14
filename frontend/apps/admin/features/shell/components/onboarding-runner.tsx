"use client";

import { useCallback, useEffect, useRef, useState, useTransition } from "react";

import type { ActionResult } from "@/lib/action-result";
import { Button, DisplayHeading, MonoLabel } from "@superhost/ui";

import { completeOnboardingAction } from "../actions";

export function OnboardingRunner({ next }: { next?: string }) {
  const [result, setResult] = useState<ActionResult | null>(null);
  const [pending, startTransition] = useTransition();
  const started = useRef(false);

  const run = useCallback(() => {
    startTransition(async () => {
      const outcome = await completeOnboardingAction(next);
      setResult(outcome);
    });
  }, [next]);

  useEffect(() => {
    if (started.current) return;
    started.current = true;
    run();
  }, [run]);

  const error = result && !result.ok ? result.error : null;

  return (
    <div className="flex flex-col gap-6">
      <MonoLabel>01 / Workspace</MonoLabel>
      <DisplayHeading as="h1" size="md" className="text-heading md:text-heading-lg">
        {pending ? "Checking" : "Almost there"}
      </DisplayHeading>
      <p className="m-0 font-sans text-body text-slate">
        {pending
          ? "Checking for invitations sent to your email."
          : "Something stopped the check. Try again."}
      </p>
      <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
        {error}
      </div>
      {!pending && error ? (
        <div>
          <Button onClick={run}>Try again</Button>
        </div>
      ) : null}
    </div>
  );
}
