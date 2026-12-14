import assert from "node:assert/strict";
import { test } from "node:test";

import {
  EXPENSE_CATEGORY_GROUP,
  expenseCategoriesIn,
  expenseCategoryValues,
  expenseFormSchema,
  type ExpenseFormValues,
  expenseInput,
  parseMajorAmount,
  toExpenseBody,
} from "./expenses.ts";

/*
 * Negative first (api.md §33, data-model.md §13.1, design-tokens.md §10.3): a bill without its
 * period is refused, an amount of zero is refused, a repair never carries a period, and a period
 * may run at most 366 days after its first day. The form schema and the request body agree.
 */

const PROPERTY = "7f0c2d4e-3b1a-4c5d-8e9f-0a1b2c3d4e5f";
const TICKET = "0b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9";

function validForm(overrides: Partial<ExpenseFormValues> = {}): ExpenseFormValues {
  return {
    propertyId: PROPERTY,
    category: "plumbing",
    billingStart: "",
    billingEnd: "",
    spentOn: "2026-11-20",
    amount: "180.00",
    currency: "GHS",
    payeeName: "Yaw Plumbing",
    payeeKind: "person",
    ticketId: "",
    description: "",
    reference: "",
    ...overrides,
  };
}

function validBill(overrides: Partial<ExpenseFormValues> = {}): ExpenseFormValues {
  return validForm({
    category: "electricity",
    billingStart: "2026-11-01",
    billingEnd: "2026-11-30",
    ...overrides,
  });
}

function messagesFor(values: ExpenseFormValues): Record<string, string> {
  const result = expenseFormSchema.safeParse(values);
  if (result.success) return {};
  const messages: Record<string, string> = {};
  for (const issue of result.error.issues) {
    const key = issue.path.join(".");
    messages[key] ??= issue.message;
  }
  return messages;
}

test("a bill without a billing period is refused by the form and the body", () => {
  const form = validBill({ billingStart: "", billingEnd: "" });
  assert.equal(messagesFor(form).billingStart, "Add the billing period this bill covers.");

  const body = {
    propertyId: PROPERTY,
    category: "electricity",
    spentOn: "2026-11-20",
    amountMinor: 18000,
    currency: "GHS",
    payee: { name: "ECG", kind: "vendor" },
    period: null,
  };
  const result = expenseInput.safeParse(body);
  assert.equal(result.success, false);
  assert.equal(result.error?.issues[0]?.message, "Add the billing period this bill covers.");
});

test("an amount of zero is refused with the contract sentence", () => {
  assert.equal(messagesFor(validForm({ amount: "0" })).amount, "Enter an amount above zero.");
  assert.equal(messagesFor(validForm({ amount: "0.00" })).amount, "Enter an amount above zero.");

  const result = expenseInput.safeParse({
    propertyId: PROPERTY,
    category: "plumbing",
    spentOn: "2026-11-20",
    amountMinor: 0,
    currency: "GHS",
    payee: { name: "Yaw", kind: "person" },
  });
  assert.equal(result.success, false);
  assert.equal(result.error?.issues[0]?.message, "Enter an amount above zero.");
});

test("a repair or supply never carries a billing period", () => {
  const messages = messagesFor(validForm({ billingStart: "2026-11-01", billingEnd: "2026-11-30" }));
  assert.deepEqual(messages, {});

  const result = expenseInput.safeParse({
    propertyId: PROPERTY,
    category: "plumbing",
    spentOn: "2026-11-20",
    amountMinor: 18000,
    currency: "GHS",
    payee: { name: "Yaw", kind: "person" },
    period: { start: "2026-11-01", end: "2026-11-30" },
  });
  assert.equal(result.success, false);
  assert.equal(result.error?.issues[0]?.message, "Only a bill has a billing period.");
});

test("a billing period ends on or after its first day and runs at most 366 days", () => {
  assert.equal(
    messagesFor(validBill({ billingStart: "2026-11-30", billingEnd: "2026-11-01" })).billingStart,
    "The last day must be on or after the first day.",
  );
  assert.equal(
    messagesFor(validBill({ billingStart: "2026-01-01", billingEnd: "2026-01-368" })).billingStart,
    "Choose real dates for the billing period.",
  );
  assert.equal(
    messagesFor(validBill({ billingStart: "2025-01-01", billingEnd: "2026-01-03" })).billingStart,
    "A billing period can be at most 366 days.",
  );
  // 366 days after the first day is the last accepted end (data-model.md §13.1 rule 2).
  assert.deepEqual(
    messagesFor(validBill({ billingStart: "2025-01-01", billingEnd: "2026-01-02" })),
    {},
  );
});

test("every category has one group, and the groups match data-model.md §13.1", () => {
  assert.equal(expenseCategoryValues.length, 30);
  assert.equal(expenseCategoriesIn("bill").length, 10);
  assert.equal(expenseCategoriesIn("repair").length, 14);
  assert.equal(expenseCategoriesIn("supply").length, 4);
  assert.equal(expenseCategoriesIn("other").length, 2);
  assert.equal(EXPENSE_CATEGORY_GROUP.electricity, "bill");
  assert.equal(EXPENSE_CATEGORY_GROUP.deep_cleaning, "repair");
  assert.equal(EXPENSE_CATEGORY_GROUP.linens, "supply");
  assert.equal(EXPENSE_CATEGORY_GROUP.payment_fees, "other");
});

test("currency must be an upper-case three-letter code and the payee needs a name", () => {
  assert.ok(messagesFor(validForm({ currency: "ghs" })).currency);
  assert.equal(
    messagesFor(validForm({ payeeName: "   " })).payeeName,
    "Give the name of the payee.",
  );
  assert.equal(
    messagesFor(validForm({ payeeName: "x".repeat(121) })).payeeName,
    "Use at most 120 characters.",
  );
  assert.equal(
    messagesFor(validForm({ reference: "r".repeat(81) })).reference,
    "Use at most 80 characters.",
  );
});

test("a valid form becomes the API body in minor units, with cleared optionals as null", () => {
  const body = toExpenseBody(validForm({ payeeName: "  Yaw Plumbing  ", ticketId: TICKET }));
  assert.deepEqual(body, {
    propertyId: PROPERTY,
    category: "plumbing",
    spentOn: "2026-11-20",
    amountMinor: 18000,
    currency: "GHS",
    payee: { name: "Yaw Plumbing", kind: "person" },
    description: null,
    reference: null,
    period: null,
    maintenanceTicketId: TICKET,
  });

  const bill = toExpenseBody(validBill({ reference: " INV-9 " }));
  assert.deepEqual(bill?.period, { start: "2026-11-01", end: "2026-11-30" });
  assert.equal(bill?.reference, "INV-9");
  assert.equal(bill?.maintenanceTicketId, null);
  assert.equal(expenseInput.safeParse(bill).success, true);
});

test("money is typed in major units and stored in minor units", () => {
  assert.equal(parseMajorAmount("180.00"), 18000);
  assert.equal(parseMajorAmount("180.5"), 18050);
  assert.equal(parseMajorAmount("180"), 18000);
  assert.equal(parseMajorAmount("1.234"), null);
  assert.equal(parseMajorAmount(""), null);
  assert.equal(parseMajorAmount("-5"), null);
  assert.equal(parseMajorAmount("1500", 0), 1500);
});
