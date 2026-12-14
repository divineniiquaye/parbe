"use client";

import { useRouter } from "next/navigation";
import { useCallback, useState, useTransition } from "react";

import {
  Button,
  buttonClass,
  Card,
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  MonoLabel,
  SectionHeading,
  toastManager,
} from "@superhost/ui";

import { rotateExportTokenAction } from "../actions";

export function ExportLink({ url, listingId }: { url: string | null; listingId: string }) {
  const router = useRouter();
  const [copied, setCopied] = useState(false);
  const [open, setOpen] = useState(false);
  const [pending, startTransition] = useTransition();

  const copy = useCallback(async () => {
    if (!url) return;
    try {
      await navigator.clipboard.writeText(url);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      toastManager.add({
        title: "Could not copy",
        description: "Select the link and copy it by hand.",
        type: "error",
      });
    }
  }, [url]);

  const rotate = useCallback(() => {
    startTransition(async () => {
      const result = await rotateExportTokenAction(listingId);
      if (result.ok) {
        setOpen(false);
        toastManager.add({
          title: "New export link issued",
          description: "Update the channel with it.",
          type: "success",
        });
        router.refresh();
      } else {
        toastManager.add({
          title: "Could not rotate",
          description: result.error,
          type: "error",
          priority: "high",
        });
      }
    });
  }, [listingId, router]);

  return (
    <Card size="sm" className="flex flex-col gap-4">
      <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
        Export link
      </SectionHeading>
      {url ? (
        <>
          <p className="m-0 break-all rounded-btn-sm bg-mist p-3 font-mono text-caption text-ink">
            {url}
          </p>
          <div className="flex flex-wrap items-center gap-3">
            <Button variant="ghost" onClick={copy}>
              {copied ? "Copied" : "Copy link"}
            </Button>
            <Dialog open={open} onOpenChange={setOpen}>
              <DialogTrigger className={buttonClass({ variant: "danger" })}>
                Rotate link
              </DialogTrigger>
              <DialogContent>
                <DialogTitle>Rotate the export link?</DialogTitle>
                <DialogDescription>
                  The current link stops working at once. Paste the new one into the channel, or its
                  calendar stops showing your stays.
                </DialogDescription>
                <div className="mt-6 flex flex-wrap justify-end gap-3">
                  <DialogClose className={buttonClass({ variant: "ghost" })}>Keep link</DialogClose>
                  <Button variant="danger" loading={pending} onClick={rotate}>
                    Rotate link
                  </Button>
                </div>
              </DialogContent>
            </Dialog>
          </div>
        </>
      ) : (
        <MonoLabel>Not available for your role</MonoLabel>
      )}
    </Card>
  );
}
