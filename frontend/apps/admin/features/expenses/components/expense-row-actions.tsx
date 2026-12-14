"use client";

import type { ActionResult } from "@/lib/action-result";
import { buttonClass } from "@superhost/ui";
import type { Expense } from "@superhost/validation";

import { DeleteExpenseDialog } from "./delete-expense-dialog";
import { ExpenseDialog } from "./expense-dialog";
import type { ExpenseChoice, ExpenseSaveAction, TicketChoice } from "./expense-form";

export function ExpenseRowActions({
  expense,
  properties,
  tickets,
  defaultCurrency,
  update,
  remove,
}: {
  expense: Expense;
  properties: ExpenseChoice[];
  tickets: TicketChoice[];
  defaultCurrency: string;
  update: ExpenseSaveAction;
  remove: (() => Promise<ActionResult<{ id: string }>>) | null;
}) {
  return (
    <div className="flex flex-wrap items-center gap-2">
      <ExpenseDialog
        mode="edit"
        action={update}
        expense={expense}
        properties={properties}
        tickets={tickets}
        defaultCurrency={defaultCurrency}
        today={expense.spentOn}
        trigger="Edit"
        triggerClassName={buttonClass({ variant: "ghost", size: "sm" })}
      />
      {remove ? <DeleteExpenseDialog remove={remove} /> : null}
    </div>
  );
}
