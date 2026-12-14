import Link from "next/link";

import { bindFirst } from "@/lib/bind";
import { formatDate } from "@/lib/dates";
import { formatMoney } from "@/lib/money";
import { MonoLabel, Table, TBody, TCell, THead, TRow } from "@superhost/ui";
import { type Expense, EXPENSE_CATEGORY_LABEL, EXPENSE_GROUP_LABEL } from "@superhost/validation";

import { deleteExpenseAction, updateExpenseAction } from "../actions";
import { formatPeriod } from "../format";
import type { ExpenseChoice, TicketChoice } from "./expense-form";
import { ExpenseRowActions } from "./expense-row-actions";

const PAYEE_LABEL = { vendor: "Vendor", person: "Person" } as const;

export function ExpenseTable({
  expenses,
  properties,
  tickets,
  defaultCurrency,
  canDelete,
}: {
  expenses: Expense[];
  properties: ExpenseChoice[];
  tickets: TicketChoice[];
  defaultCurrency: string;
  canDelete: boolean;
}) {
  return (
    <Table label="Bills and repairs">
      <THead>
        <TRow>
          <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
            Date paid
          </TCell>
          <TCell header>Property</TCell>
          <TCell header className="xl:w-[22%]">
            Category
          </TCell>
          <TCell header>Payee</TCell>
          <TCell header className="xl:whitespace-nowrap">
            Period
          </TCell>
          <TCell header className="text-right xl:whitespace-nowrap">
            Amount
          </TCell>
          <TCell header>Ticket</TCell>
          <TCell header>
            <span className="sr-only">Actions</span>
          </TCell>
        </TRow>
      </THead>
      <TBody>
        {expenses.map((expense) => (
          <ExpenseRow
            key={expense.id}
            expense={expense}
            properties={properties}
            tickets={tickets}
            defaultCurrency={defaultCurrency}
            canDelete={canDelete}
          />
        ))}
      </TBody>
    </Table>
  );
}

function ExpenseRow({
  expense,
  properties,
  tickets,
  defaultCurrency,
  canDelete,
}: {
  expense: Expense;
  properties: ExpenseChoice[];
  tickets: TicketChoice[];
  defaultCurrency: string;
  canDelete: boolean;
}) {
  return (
    <TRow>
      <TCell label="Date paid" className="xl:whitespace-nowrap">
        <span className="font-mono text-body-sm">{formatDate(expense.spentOn)}</span>
      </TCell>
      <TCell label="Property">{expense.propertyName}</TCell>
      <TCell label="Category">
        <span className="block">{EXPENSE_CATEGORY_LABEL[expense.category]}</span>
        <MonoLabel>{EXPENSE_GROUP_LABEL[expense.group]}</MonoLabel>
      </TCell>
      <TCell label="Payee">
        <span className="block">{expense.payee.name}</span>
        <MonoLabel>{PAYEE_LABEL[expense.payee.kind]}</MonoLabel>
      </TCell>
      <TCell label="Period" className="xl:whitespace-nowrap">
        <span className="font-mono text-body-sm">
          {expense.period ? formatPeriod(expense.period) : "Not a bill"}
        </span>
      </TCell>
      <TCell label="Amount" className="xl:text-right xl:whitespace-nowrap">
        <span className="font-mono text-body-sm">
          {formatMoney(expense.amountMinor, expense.currency)}
        </span>
      </TCell>
      <TCell label="Ticket">
        {expense.maintenanceTicketId ? (
          <Link
            href={`/maintenance/${expense.maintenanceTicketId}`}
            className="inline-flex min-h-11 items-center underline underline-offset-4"
          >
            Open ticket
          </Link>
        ) : (
          <span className="text-slate">None</span>
        )}
      </TCell>
      <TCell>
        <ExpenseRowActions
          expense={expense}
          properties={properties}
          tickets={tickets}
          defaultCurrency={defaultCurrency}
          update={bindFirst(updateExpenseAction, expense.id)}
          remove={canDelete ? bindFirst(deleteExpenseAction, expense.id) : null}
        />
      </TCell>
    </TRow>
  );
}
