"use client";

import { type ReactNode, useCallback, useState } from "react";

import {
  Dialog,
  DialogContent,
  DialogTitle,
  DialogTrigger,
  Sheet,
  SheetContent,
  SheetTitle,
  SheetTrigger,
} from "@superhost/ui";
import type { Expense } from "@superhost/validation";

import type { ExpensePrefill } from "../form";
import {
  type ExpenseChoice,
  ExpenseForm,
  type ExpenseSaveAction,
  type TicketChoice,
} from "./expense-form";
import { useIsWide } from "./use-is-wide";

const DIALOG_CLASS = "max-h-[calc(100dvh-2rem)] max-w-2xl overflow-y-auto";
const SHEET_CLASS = "max-h-[90dvh] p-5";
const SHEET_TITLE_CLASS = "m-0 pr-12 font-sans text-subheading-lg font-book uppercase text-ink";

export function ExpenseDialog({
  mode,
  action,
  expense,
  prefill,
  properties,
  tickets,
  defaultCurrency,
  today,
  trigger,
  triggerClassName,
}: {
  mode: "create" | "edit";
  action: ExpenseSaveAction;
  expense?: Expense;
  prefill?: ExpensePrefill;
  properties: ExpenseChoice[];
  tickets: TicketChoice[];
  defaultCurrency: string;
  today: string;
  trigger: string;
  triggerClassName?: string;
}) {
  const [open, setOpen] = useState(false);
  const wide = useIsWide();
  const onDone = useCallback(() => setOpen(false), []);
  const title = mode === "create" ? "Add expense" : "Edit expense";
  const form: ReactNode = (
    <ExpenseForm
      mode={mode}
      action={action}
      expense={expense}
      prefill={prefill}
      properties={properties}
      tickets={tickets}
      defaultCurrency={defaultCurrency}
      today={today}
      onDone={onDone}
    />
  );

  if (wide) {
    return (
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogTrigger className={triggerClassName}>{trigger}</DialogTrigger>
        <DialogContent className={DIALOG_CLASS}>
          <DialogTitle>{title}</DialogTitle>
          {form}
        </DialogContent>
      </Dialog>
    );
  }

  return (
    <Sheet open={open} onOpenChange={setOpen}>
      <SheetTrigger className={triggerClassName}>{trigger}</SheetTrigger>
      <SheetContent side="bottom" className={SHEET_CLASS}>
        <SheetTitle className={SHEET_TITLE_CLASS}>{title}</SheetTitle>
        {form}
      </SheetContent>
    </Sheet>
  );
}
