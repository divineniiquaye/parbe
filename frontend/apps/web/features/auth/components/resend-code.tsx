"use client";

import { Button } from "@superhost/ui";

export function ResendCode({
  seconds,
  pending,
  onResend,
}: {
  seconds: number;
  pending: boolean;
  onResend: () => void;
}) {
  if (seconds > 0) {
    return (
      <p className="m-0 font-sans text-body-sm text-slate">
        You can ask for a new code in {seconds} {seconds === 1 ? "second" : "seconds"}.
      </p>
    );
  }
  return (
    <Button type="button" variant="link" size="sm" loading={pending} onClick={onResend}>
      Send a new code
    </Button>
  );
}
