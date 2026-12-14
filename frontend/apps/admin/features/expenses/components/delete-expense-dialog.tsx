"use client";

import { useRouter } from "next/navigation";
import { useActionState, useCallback, useState } from "react";

import type { ActionResult } from "@/lib/action-result";
import {
  Button,
  buttonClass,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  toastManager,
} from "@superhost/ui";

export function DeleteExpenseDialog({
  remove,
}: {
  remove: () => Promise<ActionResult<{ id: string }>>;
}) {
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const close = useCallback(() => setOpen(false), []);
  const [state, formAction, pending] = useActionState<
    ActionResult<{ id: string }> | null,
    FormData
  >(async () => {
    const result = await remove();
    if (result.ok) {
      setOpen(false);
      toastManager.add({ title: "Expense deleted", type: "success" });
      router.refresh();
    }
    return result;
  }, null);

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger className={buttonClass({ variant: "danger", size: "sm" })}>
        Delete
      </DialogTrigger>
      <DialogContent className="max-w-md">
        <DialogTitle>Delete this expense?</DialogTitle>
        <DialogDescription>It is removed from the bills, the totals and Finance.</DialogDescription>
        <form action={formAction} className="mt-6 flex flex-col gap-4">
          <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
            {state && !state.ok ? state.error : null}
          </div>
          <div className="flex flex-wrap justify-end gap-3">
            <Button type="button" variant="ghost" onClick={close}>
              Cancel
            </Button>
            <Button type="submit" variant="danger" loading={pending}>
              Delete
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
