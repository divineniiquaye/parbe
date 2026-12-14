import Link from "next/link";

import { ApiError } from "@/lib/api";
import { buttonClass, ButtonLink, Card, MonoLabel } from "@superhost/ui";
import {
  analyticsDefaultRange,
  type Expense,
  type ExpenseSummary,
  type Page,
} from "@superhost/validation";

import { createExpenseAction } from "../actions";
import { expenseHref, expensePresetOptions, type ExpenseView } from "../range";
import { getExpenseSummary, listExpenses } from "../server";
import { ExpenseDialog } from "./expense-dialog";
import { ExpenseFilters } from "./expense-filters";
import type { ExpenseChoice, TicketChoice } from "./expense-form";
import { ExpenseTable } from "./expense-table";
import { ExpenseTotals } from "./expense-totals";

export async function BillsTab({
  view,
  cursor,
  properties,
  tickets,
  defaultCurrency,
  today,
  canDelete,
}: {
  view: ExpenseView;
  cursor?: string;
  properties: ExpenseChoice[];
  tickets: TicketChoice[];
  defaultCurrency: string;
  today: string;
  canDelete: boolean;
}) {
  let page: Page<Expense>;
  let summary: ExpenseSummary;
  try {
    [page, summary] = await Promise.all([
      listExpenses({
        from: view.range.from,
        to: view.range.to,
        propertyId: view.propertyId || undefined,
        group: view.group || undefined,
        category: view.category || undefined,
        cursor,
      }),
      getExpenseSummary(view.range),
    ]);
  } catch (error) {
    if (!(error instanceof ApiError)) throw error;
    return <LoadError href={expenseHref(view, cursor)} />;
  }

  return (
    <div className="flex flex-col gap-6">
      <ExpenseFilters
        view={view}
        properties={properties}
        presets={expensePresetOptions(today)}
        defaultRange={analyticsDefaultRange(today)}
      />
      {view.problem ? (
        <p role="status" className="m-0 font-sans text-body-sm text-slate">
          {view.problem}
        </p>
      ) : null}

      <ExpenseTotals summary={summary} />

      {page.data.length === 0 ? (
        <Card tone="mist" size="sm" className="flex flex-col items-start gap-3">
          <MonoLabel>Nothing recorded</MonoLabel>
          <p className="m-0 font-sans text-body text-slate">No bills or repairs in this period.</p>
          <div className="mt-2">
            <AddExpenseButton
              properties={properties}
              tickets={tickets}
              defaultCurrency={defaultCurrency}
              today={today}
            />
          </div>
        </Card>
      ) : (
        <>
          <div className="flex justify-end">
            <AddExpenseButton
              properties={properties}
              tickets={tickets}
              defaultCurrency={defaultCurrency}
              today={today}
            />
          </div>
          <ExpenseTable
            expenses={page.data}
            properties={properties}
            tickets={tickets}
            defaultCurrency={defaultCurrency}
            canDelete={canDelete}
          />
          {page.nextCursor ? (
            <div className="flex justify-end">
              <ButtonLink
                as={Link}
                href={expenseHref(view, page.nextCursor)}
                variant="ghost"
                size="sm"
              >
                Next page
              </ButtonLink>
            </div>
          ) : null}
        </>
      )}
    </div>
  );
}

function AddExpenseButton({
  properties,
  tickets,
  defaultCurrency,
  today,
}: {
  properties: ExpenseChoice[];
  tickets: TicketChoice[];
  defaultCurrency: string;
  today: string;
}) {
  return (
    <ExpenseDialog
      mode="create"
      action={createExpenseAction}
      properties={properties}
      tickets={tickets}
      defaultCurrency={defaultCurrency}
      today={today}
      trigger="Add expense"
      triggerClassName={buttonClass({ size: "sm" })}
    />
  );
}

function LoadError({ href }: { href: string }) {
  return (
    <Card role="alert" size="sm" className="flex flex-col items-start gap-4">
      <MonoLabel>Error</MonoLabel>
      <p className="m-0 font-sans text-body text-ink">
        Bills and repairs could not load. Try again.
      </p>
      <ButtonLink as={Link} href={href} variant="ghost" size="sm">
        Try again
      </ButtonLink>
    </Card>
  );
}
