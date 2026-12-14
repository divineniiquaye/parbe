"use client";

import { startTransition, useActionState, useCallback, useEffect } from "react";

import type { ActionResult } from "@/lib/action-result";
import { Button, toastManager } from "@superhost/ui";
import type { IntegrationProvider, ProviderTestResult } from "@superhost/validation";

import { testProviderAction } from "../actions";

export function TestConnectionButton({
  provider,
  blocker,
}: {
  provider: IntegrationProvider;
  blocker: string | null;
}) {
  const test = useCallback(
    (previous: ActionResult<ProviderTestResult> | null, formData: FormData) =>
      testProviderAction(provider, previous, formData),
    [provider],
  );
  const [state, formAction, pending] = useActionState<
    ActionResult<ProviderTestResult> | null,
    FormData
  >(test, null);

  const run = useCallback(() => {
    const payload = new FormData();
    payload.set("payload", "{}");
    startTransition(() => formAction(payload));
  }, [formAction]);

  const result = state && state.ok ? state.data : null;
  const error = state && !state.ok ? state.error : result && !result.ok ? result.error : null;

  useEffect(() => {
    if (result?.ok) toastManager.add({ title: "Paystack answered", type: "success" });
  }, [result]);

  return (
    <div className="flex flex-col items-end gap-2">
      <Button
        type="button"
        variant="ghost"
        size="sm"
        loading={pending}
        disabled={blocker !== null}
        onClick={run}
      >
        Test connection
      </Button>
      {blocker ? <p className="m-0 font-sans text-body-sm text-slate">{blocker}</p> : null}
      {error ? <p className="m-0 font-sans text-body-sm text-danger">{error}</p> : null}
      {result?.ok ? <p className="m-0 font-sans text-body-sm text-slate">The key works.</p> : null}
    </div>
  );
}
