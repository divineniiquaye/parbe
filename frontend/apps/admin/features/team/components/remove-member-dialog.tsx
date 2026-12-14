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

import { removeMemberAction } from "../actions";

export function RemoveMemberDialog({ memberId, name }: { memberId: string; name: string }) {
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pending, startTransition] = useTransition();

  const remove = useCallback(() => {
    setError(null);
    startTransition(async () => {
      const result = await removeMemberAction(memberId);
      if (result.ok) {
        setOpen(false);
        toastManager.add({ title: `${name} removed`, type: "success" });
      } else {
        setError(result.error);
      }
    });
  }, [memberId, name]);

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        className={cn(buttonClass({ variant: "danger", size: "sm" }), "min-h-11")}
        aria-label={`Remove ${name}`}
      >
        Remove
      </DialogTrigger>
      <DialogContent>
        <DialogTitle>Remove {name}?</DialogTitle>
        <DialogDescription>
          They lose access to this organization at once. Their open cleanings and tickets become
          unassigned, and nothing else is deleted.
        </DialogDescription>
        <div aria-live="polite" className="mt-4 min-h-5 font-sans text-body-sm text-danger">
          {error}
        </div>
        <div className="mt-4 flex flex-wrap justify-end gap-3">
          <DialogClose className={cn(buttonClass({ variant: "ghost", size: "sm" }), "min-h-11")}>
            Keep member
          </DialogClose>
          <Button variant="danger" size="sm" loading={pending} onClick={remove}>
            Remove member
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
