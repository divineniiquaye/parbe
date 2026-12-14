"use client";

import { useRouter } from "next/navigation";
import { useCallback, useState, useTransition } from "react";

import {
  Button,
  buttonClass,
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  useToast,
} from "@superhost/ui";

import { checkOutAction } from "../actions";

export function CheckOutButton({
  reservationId,
  guestName,
}: {
  reservationId: string;
  guestName: string;
}) {
  const router = useRouter();
  const toast = useToast();
  const [pending, startTransition] = useTransition();
  const [open, setOpen] = useState(false);

  const start = useCallback(() => setOpen(true), []);

  const run = useCallback(() => {
    startTransition(async () => {
      const result = await checkOutAction(reservationId);
      if (result.ok) {
        setOpen(false);
        toast.success("Checked out", `Cleaning scheduled for ${guestName}'s stay.`);
        router.refresh();
      } else {
        toast.error("Check-out failed", result.error);
      }
    });
  }, [guestName, reservationId, router, toast]);

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <Button
        variant="ghost"
        size="sm"
        loading={pending}
        onClick={start}
        aria-label={`Check out ${guestName}`}
      >
        Check out
      </Button>
      <DialogContent>
        <DialogTitle>Check out {guestName}?</DialogTitle>
        <DialogDescription>
          This closes the stay and creates the turnover cleaning. A checked-out stay cannot be
          reopened.
        </DialogDescription>
        <div className="mt-6 flex flex-wrap justify-end gap-3">
          <DialogClose className={buttonClass({ variant: "ghost", size: "sm" })}>
            Keep as is
          </DialogClose>
          <Button variant="danger" size="sm" loading={pending} onClick={run}>
            Check out
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
