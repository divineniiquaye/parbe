import assert from "node:assert/strict";
import { test } from "node:test";

import type { Expense } from "@superhost/validation";

import {
  expenseFieldMessage,
  expenseFormDefaults,
  expenseFormField,
  expenseRuleMessage,
} from "./form.ts";
import { formatPeriod } from "./format.ts";

/*
 * Negative first (api.md §33, design-tokens.md §10.3): a server refusal lands on the field it names,
 * with the contract's sentence; an unknown rule is not invented into a message; a new expense never
 * carries an amount, and "Record as expense" fills only the property and the ticket.
 */

const PROPERTY = "7f0c2d4e-3b1a-4c5d-8e9f-0a1b2c3d4e5f";
const OTHER = "1a2b3c4d-5e6f-4a7b-8c9d-0e1f2a3b4c5d";
const TICKET = "0b1c2d3e-4f50-4617-8293-a4b5c6d7e8f9";

const bill: Expense = {
  id: "9a8b7c6d-5e4f-4321-8765-43210fedcba9",
  propertyId: PROPERTY,
  propertyName: "Airport Loft",
  category: "electricity",
  group: "bill",
  spentOn: "2026-11-20",
  amountMinor: 18050,
  currency: "GHS",
  payee: { name: "ECG", kind: "vendor" },
  description: "",
  reference: "INV-9",
  period: { start: "2026-11-01", end: "2026-11-30" },
  maintenanceTicketId: null,
  createdAt: "2026-11-20T10:00:00Z",
  updatedAt: "2026-11-20T10:00:00Z",
};

test("a new expense has no amount and no category; a ticket prefill fills only the property and ticket", () => {
  const values = expenseFormDefaults({
    prefill: { propertyId: OTHER, ticketId: TICKET },
    propertyIds: [PROPERTY, OTHER],
    defaultCurrency: "GHS",
    today: "2026-12-02",
  });
  assert.equal(values.propertyId, OTHER);
  assert.equal(values.ticketId, TICKET);
  assert.equal(values.amount, "");
  assert.equal(values.category, "");
  assert.equal(values.payeeKind, "vendor");
  assert.equal(values.spentOn, "2026-12-02");
});

test("a new expense without a prefill takes the first property and the org currency", () => {
  const values = expenseFormDefaults({
    propertyIds: [PROPERTY],
    defaultCurrency: "USD",
    today: "2026-12-02",
  });
  assert.equal(values.propertyId, PROPERTY);
  assert.equal(values.currency, "USD");
  assert.equal(values.ticketId, "");
});

test("an edited bill shows its period and its amount in major units", () => {
  const values = expenseFormDefaults({
    expense: bill,
    propertyIds: [PROPERTY],
    defaultCurrency: "USD",
    today: "2026-12-02",
  });
  assert.equal(values.amount, "180.50");
  assert.equal(values.billingStart, "2026-11-01");
  assert.equal(values.billingEnd, "2026-11-30");
  assert.equal(values.currency, "GHS");
  assert.equal(values.payeeName, "ECG");
});

test("server field names land on the form's field names", () => {
  assert.equal(expenseFormField("amountMinor"), "amount");
  assert.equal(expenseFormField("period.end"), "billingStart");
  assert.equal(expenseFormField("payee.name"), "payeeName");
  assert.equal(expenseFormField("maintenanceTicketId"), "ticketId");
  assert.equal(expenseFormField("spentOn"), "spentOn");
  assert.equal(expenseFormField("vault"), undefined);
});

test("the 422 rules and the 400 period and amount read as design-tokens.md §10.3 says", () => {
  assert.equal(
    expenseRuleMessage("billing_period_required"),
    "Add the billing period this bill covers.",
  );
  assert.equal(
    expenseRuleMessage("ticket_property_mismatch"),
    "That ticket belongs to another property.",
  );
  assert.equal(expenseRuleMessage("some_other_rule"), undefined);
  assert.equal(
    expenseFieldMessage("period.end", "must be at most 366 days after the start"),
    "A billing period can be at most 366 days.",
  );
  assert.equal(
    expenseFieldMessage("amountMinor", "must be above zero"),
    "Enter an amount above zero.",
  );
});

test("a period reads as two short days, both inclusive, in UTC", () => {
  assert.equal(formatPeriod({ start: "2026-11-01", end: "2026-11-30" }), "1 Nov to 30 Nov");
  assert.equal(formatPeriod({ start: "2026-03-01", end: "2026-03-01" }), "1 Mar to 1 Mar");
});
