// Relative, not "@/": the node test runner loads this file without the app's path aliases.
import { type Expense, type ExpenseFormValues, minorDigits } from "@superhost/validation";

import { toMoneyInput } from "../../lib/money.ts";

/*
 * Pure helpers for the expense form: the defaults of a new or an edited expense, and the mapping of
 * a server refusal onto the form's own field names (design-tokens.md §10.3). No React and no server
 * code here, so the node tests cover them.
 */

export interface ExpensePrefill {
  propertyId?: string;
  ticketId?: string;
}

export function expenseFormDefaults(input: {
  expense?: Expense;
  prefill?: ExpensePrefill;
  propertyIds: readonly string[];
  defaultCurrency: string;
  today: string;
}): ExpenseFormValues {
  const { expense, prefill, propertyIds, defaultCurrency, today } = input;
  if (expense) {
    return {
      propertyId: expense.propertyId,
      category: expense.category,
      billingStart: expense.period?.start ?? "",
      billingEnd: expense.period?.end ?? "",
      spentOn: expense.spentOn,
      amount: toMoneyInput(expense.amountMinor, minorDigits(expense.currency)),
      currency: expense.currency,
      payeeName: expense.payee.name,
      payeeKind: expense.payee.kind,
      ticketId: expense.maintenanceTicketId ?? "",
      description: expense.description,
      reference: expense.reference,
    };
  }
  const property = prefill?.propertyId ?? propertyIds[0] ?? "";
  return {
    propertyId: property,
    category: "",
    billingStart: "",
    billingEnd: "",
    spentOn: today,
    amount: "",
    currency: defaultCurrency,
    payeeName: "",
    payeeKind: "vendor",
    ticketId: prefill?.ticketId ?? "",
    description: "",
    reference: "",
  };
}

export function expenseFormField(serverKey: string): string | undefined {
  if (serverKey === "amountMinor" || serverKey === "amount") return "amount";
  if (serverKey === "period" || serverKey.startsWith("period.")) return "billingStart";
  if (serverKey === "payee.name") return "payeeName";
  if (serverKey === "payee.kind") return "payeeKind";
  if (serverKey === "maintenanceTicketId" || serverKey === "ticketId") return "ticketId";
  if (
    serverKey === "propertyId" ||
    serverKey === "category" ||
    serverKey === "spentOn" ||
    serverKey === "currency" ||
    serverKey === "description" ||
    serverKey === "reference"
  ) {
    return serverKey;
  }
  return undefined;
}

export function expenseFieldMessage(serverKey: string, serverMessage: string): string {
  if (serverKey === "amountMinor" || serverKey === "amount") return "Enter an amount above zero.";
  if (serverKey === "period" || serverKey.startsWith("period.")) {
    return serverMessage.includes("366")
      ? "A billing period can be at most 366 days."
      : "Check the billing period.";
  }
  if (serverKey === "payee.name") return "Use 1 to 120 characters for the payee.";
  return "Check this field.";
}

export function expenseRuleMessage(rule: string): string | undefined {
  if (rule === "billing_period_required") return "Add the billing period this bill covers.";
  if (rule === "ticket_property_mismatch") return "That ticket belongs to another property.";
  return undefined;
}
