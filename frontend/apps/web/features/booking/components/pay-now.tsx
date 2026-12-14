"use client";

import { useCallback, useId, useState, useTransition } from "react";

import { Button } from "@superhost/ui";

import { startPaymentAction } from "../actions";

export function PayNow({
  bookingRef,
  amountLabel,
  disabled = false,
  reason,
}: {
  bookingRef: string;
  amountLabel: string;
  disabled?: boolean;
  reason?: string;
}) {
  const [pending, startTransition] = useTransition();
  const [error, setError] = useState<string | null>(null);
  const reasonId = useId();

  const pay = useCallback(() => {
    setError(null);
    startTransition(async () => {
      const result = await startPaymentAction(bookingRef);
      if (result?.error) setError(result.error);
    });
  }, [bookingRef]);

  return (
    <div className="flex flex-col gap-2">
      <Button
        type="button"
        loading={pending}
        disabled={disabled}
        aria-describedby={disabled && reason ? reasonId : undefined}
        onClick={pay}
      >
        Pay {amountLabel}
      </Button>
      {disabled && reason ? (
        <p id={reasonId} className="m-0 font-sans text-body-sm text-slate">
          {reason}
        </p>
      ) : null}
      <p aria-live="polite" className="m-0 font-sans text-body-sm text-danger">
        {error}
      </p>
    </div>
  );
}
