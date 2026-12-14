"use server";

import { revalidatePath } from "next/cache";
import type { ZodError } from "zod";

import { type ActionResult, failure } from "@/lib/action-result";
import { ApiError } from "@/lib/api";
import { actionFailure } from "@/lib/api-errors";
import { orgApi } from "@/lib/org";
import { parsePayload } from "@/lib/payload";
import { type Expense, expenseInput, uuid } from "@superhost/validation";

import { expenseFieldMessage, expenseFormField, expenseRuleMessage } from "./form";

/*
 * Expense mutations (api.md §33). Each action checks the body, calls the API for the active org, and
 * maps the refusal onto the form's field names. The API decides who may write or delete (§33).
 */

function revalidateExpenses(): void {
  revalidatePath("/maintenance");
  revalidatePath("/analytics");
}

function invalidExpense(error: ZodError): ActionResult<never> {
  const fields: Record<string, string> = {};
  for (const issue of error.issues) {
    const field = expenseFormField(issue.path.join("."));
    if (field && fields[field] === undefined) fields[field] = issue.message;
  }
  return { ok: false, error: "Check the highlighted fields.", fields };
}

function expenseFailure(error: unknown): ActionResult<never> {
  if (!(error instanceof ApiError)) throw error;
  if (error.status === 422) {
    const rule = typeof error.details?.rule === "string" ? error.details.rule : "";
    const message = expenseRuleMessage(rule);
    if (message) {
      const field = rule === "ticket_property_mismatch" ? "ticketId" : "billingStart";
      return { ok: false, error: message, fields: { [field]: message } };
    }
  }
  const raw = error.details?.fields;
  if (error.status === 400 && raw && typeof raw === "object") {
    const fields: Record<string, string> = {};
    for (const [key, message] of Object.entries(raw)) {
      const field = expenseFormField(key);
      if (field && typeof message === "string") fields[field] = expenseFieldMessage(key, message);
    }
    if (Object.keys(fields).length > 0)
      return { ok: false, error: "Check the highlighted fields.", fields };
  }
  return actionFailure(error);
}

export async function createExpenseAction(
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  const parsed = expenseInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidExpense(parsed.error);
  try {
    const expense = await orgApi<Expense>("/v1/expenses", { method: "POST", body: parsed.data });
    revalidateExpenses();
    return { ok: true, data: { id: expense.id } };
  } catch (error) {
    return expenseFailure(error);
  }
}

export async function updateExpenseAction(
  id: string,
  _previous: ActionResult<{ id: string }> | null,
  formData: FormData,
): Promise<ActionResult<{ id: string }>> {
  if (!uuid.safeParse(id).success) return failure("That expense does not exist.");
  const parsed = expenseInput.safeParse(parsePayload(formData));
  if (!parsed.success) return invalidExpense(parsed.error);
  try {
    await orgApi<Expense>(`/v1/expenses/${id}`, { method: "PATCH", body: parsed.data });
    revalidateExpenses();
    return { ok: true, data: { id } };
  } catch (error) {
    return expenseFailure(error);
  }
}

export async function deleteExpenseAction(id: string): Promise<ActionResult<{ id: string }>> {
  if (!uuid.safeParse(id).success) return failure("That expense does not exist.");
  try {
    await orgApi<undefined>(`/v1/expenses/${id}`, { method: "DELETE" });
    revalidateExpenses();
    return { ok: true, data: { id } };
  } catch (error) {
    return expenseFailure(error);
  }
}
