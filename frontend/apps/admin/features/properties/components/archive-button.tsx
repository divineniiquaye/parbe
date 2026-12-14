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
  useToast,
} from "@superhost/ui";

import { archivePropertyAction } from "../actions";

export function ArchiveButton({ propertyId, name }: { propertyId: string; name: string }) {
  const router = useRouter();
  const toast = useToast();
  const [open, setOpen] = useState(false);
  const [pending, startTransition] = useTransition();

  const archive = useCallback(() => {
    startTransition(async () => {
      const result = await archivePropertyAction(propertyId);
      if (result.ok) {
        setOpen(false);
        toast.success("Property archived", name);
        router.push("/properties");
      } else {
        toast.error("Could not archive", result.error);
      }
    });
  }, [name, propertyId, router, toast]);

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger className={buttonClass({ variant: "danger", size: "sm" })}>
        Archive
      </DialogTrigger>
      <DialogContent>
        <DialogTitle>Archive {name}?</DialogTitle>
        <DialogDescription>
          The property leaves the active list. New stays, blocks and cleaning tasks are refused from
          now on. Archiving cannot be undone in this version; its history stays.
        </DialogDescription>
        <div className="mt-6 flex flex-wrap justify-end gap-3">
          <DialogClose className={buttonClass({ variant: "ghost", size: "sm" })}>
            Cancel
          </DialogClose>
          <Button variant="danger" size="sm" loading={pending} onClick={archive}>
            Archive property
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
