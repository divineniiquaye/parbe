import { orgApi } from "@/lib/org";
import type {
  Expense,
  ExpenseCategory,
  ExpenseGroup,
  ExpenseSummary,
  Page,
} from "@superhost/validation";

/*
 * Expense reads (api.md §33). Every call goes through the active org (orgApi), so the API filters
 * by org and answers 404 for another org's rows. Money is per currency; nothing is summed here.
 */

export interface ExpenseFilters {
  from: string;
  to: string;
  propertyId?: string;
  category?: ExpenseCategory;
  group?: ExpenseGroup;
  cursor?: string;
}

export function listExpenses(filters: ExpenseFilters): Promise<Page<Expense>> {
  return orgApi<Page<Expense>>("/v1/expenses", { query: { ...filters, limit: 50 } });
}

export function getExpenseSummary(range: { from: string; to: string }): Promise<ExpenseSummary> {
  return orgApi<ExpenseSummary>("/v1/expenses/summary", { query: range });
}
