"use client";

import { useCallback, useState, useTransition } from "react";

import { Button, toastManager } from "@superhost/ui";
import type { InvitationEmailStatus } from "@superhost/validation";

import { resendInvitationAction } from "../actions";
import { type DeliveryChannel, deliveryStatusLabel } from "../invitation-email";

export function ResendInvitationButton({
  invitationId,
  contact,
  channel,
}: {
  invitationId: string;
  contact: string;
  channel: DeliveryChannel;
}) {
  const [status, setStatus] = useState<InvitationEmailStatus | null>(null);
  const [pending, startTransition] = useTransition();

  const resend = useCallback(() => {
    setStatus(null);
    startTransition(async () => {
      const result = await resendInvitationAction(invitationId);
      if (result.ok) {
        setStatus(result.data.emailStatus ?? result.data.smsStatus ?? null);
      } else {
        toastManager.add({
          title: "Could not resend",
          description: result.error,
          type: "error",
          priority: "high",
        });
      }
    });
  }, [invitationId]);

  return (
    <>
      <Button
        variant="ghost"
        size="sm"
        loading={pending}
        onClick={resend}
        aria-label={`Resend the invitation to ${contact}`}
      >
        Resend
      </Button>
      {/* Always in the page so it is announced; it takes its own line once it has text. */}
      <p
        role="status"
        className="order-last m-0 basis-full font-sans text-body-sm text-slate empty:sr-only"
      >
        {status ? deliveryStatusLabel(status, channel) : null}
      </p>
    </>
  );
}
