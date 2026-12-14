"use client";

import { useCallback, useState, useTransition } from "react";

import {
  Button,
  buttonClass,
  cn,
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  toastManager,
} from "@superhost/ui";

import { revokeInvitationAction } from "../actions";

export function RevokeInvitationButton({
  invitationId,
  contact,
}: {
  invitationId: string;
  contact: string;
}) {
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pending, startTransition] = useTransition();

  const revoke = useCallback(() => {
    setError(null);
    startTransition(async () => {
      const result = await revokeInvitationAction(invitationId);
      if (result.ok) {
        setOpen(false);
        toastManager.add({ title: `Invitation for ${contact} revoked`, type: "success" });
      } else {
        setError(result.error);
      }
    });
  }, [contact, invitationId]);

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        className={cn(buttonClass({ variant: "ghost", size: "sm" }), "min-h-11")}
        aria-label={`Revoke the invitation for ${contact}`}
      >
        Revoke
      </DialogTrigger>
      <DialogContent>
        <DialogTitle>Revoke the invitation for {contact}?</DialogTitle>
        <DialogDescription>
          The invitation stops working at once. You can invite them again later.
        </DialogDescription>
        <div aria-live="polite" className="mt-4 min-h-5 font-sans text-body-sm text-danger">
          {error}
        </div>
        <div className="mt-4 flex flex-wrap justify-end gap-3">
          <DialogClose className={cn(buttonClass({ variant: "ghost", size: "sm" }), "min-h-11")}>
            Keep invitation
          </DialogClose>
          <Button variant="danger" size="sm" loading={pending} onClick={revoke}>
            Revoke invitation
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
