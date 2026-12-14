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
  DialogTrigger,
  toastManager,
} from "@superhost/ui";

import { deleteListingAction } from "../actions";

export function DeleteListing({ listingId, title }: { listingId: string; title: string }) {
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const [pending, startTransition] = useTransition();

  const remove = useCallback(() => {
    startTransition(async () => {
      const result = await deleteListingAction(listingId);
      if (result.ok) {
        setOpen(false);
        toastManager.add({ title: "Listing deleted", description: title, type: "success" });
        router.push("/listings");
      } else {
        toastManager.add({
          title: "Could not delete",
          description: result.error,
          type: "error",
          priority: "high",
        });
      }
    });
  }, [listingId, router, title]);

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger className={buttonClass({ variant: "danger", size: "sm" })}>
        Delete listing
      </DialogTrigger>
      <DialogContent>
        <DialogTitle>Delete {title}?</DialogTitle>
        <DialogDescription>
          The listing and its iCal link are removed. A listing with stays cannot be deleted: pause
          it instead, so the calendar keeps its history.
        </DialogDescription>
        <div className="mt-6 flex flex-wrap justify-end gap-3">
          <DialogClose className={buttonClass({ variant: "ghost", size: "sm" })}>
            Cancel
          </DialogClose>
          <Button variant="danger" size="sm" loading={pending} onClick={remove}>
            Delete listing
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
