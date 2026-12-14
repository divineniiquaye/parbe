"use client";

import { useRouter } from "next/navigation";
import { useCallback, useState, useTransition } from "react";

import type { ActionResult } from "@/lib/action-result";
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

import { deleteBotAnswerAction, deleteCannedReplyAction } from "../actions";

/*
 * Delete with a confirm (design-tokens.md §8.8). The row names the item; the dialog repeats its
 * name, says the removal cannot be undone, and only the confirm calls the API.
 */

export function DeleteCatalogueDialog({
  kind,
  id,
  name,
}: {
  kind: "bot" | "canned";
  id: string;
  name: string;
}) {
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const [pending, startTransition] = useTransition();
  const noun = kind === "bot" ? "quick question" : "canned reply";

  const confirm = useCallback(() => {
    startTransition(async () => {
      const action = kind === "bot" ? deleteBotAnswerAction(id) : deleteCannedReplyAction(id);
      const result: ActionResult<{ id: string }> | null = await action.catch(() => null);
      if (!result || !result.ok) {
        toastManager.add({
          title: `Could not delete the ${noun}`,
          description: result && !result.ok ? result.error : undefined,
          type: "error",
          priority: "high",
        });
        return;
      }
      setOpen(false);
      toastManager.add({ title: `Deleted the ${noun}`, type: "success" });
      router.refresh();
    });
  }, [id, kind, noun, router]);

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger className={buttonClass({ variant: "ghost", size: "sm" })}>
        Delete
      </DialogTrigger>
      <DialogContent>
        <DialogTitle>Delete {noun}?</DialogTitle>
        <DialogDescription>
          “{name}” will be removed from the chat settings. This cannot be undone.
        </DialogDescription>
        <div className="mt-6 flex flex-wrap justify-end gap-3">
          <DialogClose className={buttonClass({ variant: "ghost" })}>Cancel</DialogClose>
          <Button variant="danger" loading={pending} onClick={confirm}>
            Delete
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
