"use client";

import { useRouter } from "next/navigation";
import { useCallback, useState } from "react";

import {
  Button,
  buttonClass,
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
} from "@superhost/ui";

import { cancelBookingAction } from "../../booking";

export function CancelRequest({ bookingRef }: { bookingRef: string }) {
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const cancel = useCallback(async () => {
    setPending(true);
    setError(null);
    const result = await cancelBookingAction(bookingRef);
    setPending(false);
    if (result.ok) {
      setOpen(false);
      router.refresh();
      return;
    }
    setError(result.error);
  }, [bookingRef, router]);

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger className={buttonClass({ variant: "danger", size: "sm" })}>
        Cancel request
      </DialogTrigger>
      <DialogContent>
        <DialogTitle>Cancel this request?</DialogTitle>
        <DialogDescription>
          The dates stop being held for you and we will not confirm this stay. You can send a new
          request at any time.
        </DialogDescription>
        <p
          aria-live="polite"
          className={
            error
              ? "m-0 mt-4 font-sans text-body-sm text-danger"
              : "m-0 mt-4 min-h-5 font-sans text-body-sm text-slate"
          }
        >
          {error ?? ""}
        </p>
        <div className="mt-5 flex flex-wrap justify-end gap-3">
          <DialogClose className={buttonClass({ variant: "ghost", size: "sm" })}>
            Keep request
          </DialogClose>
          <Button variant="danger" size="sm" loading={pending} onClick={cancel}>
            Cancel request
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
