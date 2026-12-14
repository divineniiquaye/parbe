import { z } from "zod";

import { currency, isoDate, isRealDate, uuid } from "./common.ts";

/*
 * Expenses: bills, repairs, supplies and other costs a property pays for (api.md §33,
 * data-model.md §13). The request body is camelCase and strict, the same shape the API takes. The
 * form schema is the admin's typed form, with inputs as strings; `toExpenseBody` turns a valid form
 * into the body. The API checks every rule again on each request.
 */

export const expenseCategoryValues = [
  // bills (billing period required)
  "electricity",
  "water",
  "gas",
  "internet",
  "tv_subscription",
  "waste_collection",
  "service_charge",
  "security_service",
  "generator_fuel",
  "property_rates",
  // repairs and upkeep
  "bulb_replacement",
  "ac_service",
  "plumbing",
  "electrical_repair",
  "painting",
  "pest_control",
  "appliance_repair",
  "carpentry",
  "locksmith",
  "roofing",
  "generator_service",
  "water_tank_cleaning",
  "landscaping",
  "deep_cleaning",
  // supplies and other
  "cleaning_supplies",
  "toiletries",
  "linens",
  "furniture",
  "payment_fees",
  "other",
] as const;
export const expenseCategory = z.enum(expenseCategoryValues, { error: "Choose a category." });
export type ExpenseCategory = z.infer<typeof expenseCategory>;

export const expenseGroupValues = ["bill", "repair", "supply", "other"] as const;
export const expenseGroup = z.enum(expenseGroupValues);
export type ExpenseGroup = z.infer<typeof expenseGroup>;

export const payeeKindValues = ["vendor", "person"] as const;
export const payeeKind = z.enum(payeeKindValues, { error: "Choose vendor or person." });
export type PayeeKind = z.infer<typeof payeeKind>;

export const EXPENSE_CATEGORY_GROUP: Record<ExpenseCategory, ExpenseGroup> = {
  electricity: "bill",
  water: "bill",
  gas: "bill",
  internet: "bill",
  tv_subscription: "bill",
  waste_collection: "bill",
  service_charge: "bill",
  security_service: "bill",
  generator_fuel: "bill",
  property_rates: "bill",
  bulb_replacement: "repair",
  ac_service: "repair",
  plumbing: "repair",
  electrical_repair: "repair",
  painting: "repair",
  pest_control: "repair",
  appliance_repair: "repair",
  carpentry: "repair",
  locksmith: "repair",
  roofing: "repair",
  generator_service: "repair",
  water_tank_cleaning: "repair",
  landscaping: "repair",
  deep_cleaning: "repair",
  cleaning_supplies: "supply",
  toiletries: "supply",
  linens: "supply",
  furniture: "supply",
  payment_fees: "other",
  other: "other",
};

export const EXPENSE_CATEGORY_LABEL: Record<ExpenseCategory, string> = {
  electricity: "Electricity",
  water: "Water",
  gas: "Gas",
  internet: "Internet",
  tv_subscription: "TV subscription",
  waste_collection: "Waste collection",
  service_charge: "Service charge",
  security_service: "Security service",
  generator_fuel: "Generator fuel",
  property_rates: "Property rates",
  bulb_replacement: "Bulb replacement",
  ac_service: "AC service",
  plumbing: "Plumbing",
  electrical_repair: "Electrical repair",
  painting: "Painting",
  pest_control: "Pest control",
  appliance_repair: "Appliance repair",
  carpentry: "Carpentry",
  locksmith: "Locksmith",
  roofing: "Roofing",
  generator_service: "Generator service",
  water_tank_cleaning: "Water tank cleaning",
  landscaping: "Landscaping",
  deep_cleaning: "Deep cleaning",
  cleaning_supplies: "Cleaning supplies",
  toiletries: "Toiletries",
  linens: "Linens",
  furniture: "Furniture",
  payment_fees: "Payment fees",
  other: "Other",
};

export const EXPENSE_GROUP_LABEL: Record<ExpenseGroup, string> = {
  bill: "Bills",
  repair: "Repairs",
  supply: "Supplies",
  other: "Other",
};

export function expenseCategoriesIn(group: ExpenseGroup): ExpenseCategory[] {
  return expenseCategoryValues.filter((category) => EXPENSE_CATEGORY_GROUP[category] === group);
}

export const EXPENSE_CURRENCIES = ["GHS", "USD", "EUR", "GBP"] as const;

export const EXPENSE_PERIOD_MAX_DAYS = 366;

const DAY_MS = 24 * 60 * 60 * 1000;

function dayNumber(iso: string): number {
  const [year = 1970, month = 1, day = 1] = iso.split("-").map(Number);
  return Date.UTC(year, month - 1, day) / DAY_MS;
}

export function billingPeriodProblem(start: string, end: string): string | undefined {
  if (!isRealDate(start) || !isRealDate(end)) return "Choose real dates for the billing period.";
  const days = dayNumber(end) - dayNumber(start);
  if (days < 0) return "The last day must be on or after the first day.";
  if (days > EXPENSE_PERIOD_MAX_DAYS) return "A billing period can be at most 366 days.";
  return undefined;
}

export function minorDigits(code: string): number {
  try {
    return (
      new Intl.NumberFormat("en-US", { style: "currency", currency: code }).resolvedOptions()
        .maximumFractionDigits ?? 2
    );
  } catch {
    return 2;
  }
}

export function parseMajorAmount(value: string, digits = 2): number | null {
  const trimmed = value.trim();
  if (trimmed === "") return null;
  const pattern = new RegExp(`^\\d+(\\.\\d{0,${digits}})?$`);
  if (!pattern.test(trimmed)) return null;
  const [whole = "0", fraction = ""] = trimmed.split(".");
  return Number(whole) * 10 ** digits + Number(fraction.padEnd(digits, "0"));
}

// ---------------------------------------------------------------------------------------------
// Request body (POST and PATCH; api.md §33)
// ---------------------------------------------------------------------------------------------

const payeeName = z
  .string()
  .trim()
  .min(1, "Give the name of the payee.")
  .max(120, "Use at most 120 characters.");

export const billingPeriodInput = z.strictObject({
  start: isoDate,
  end: isoDate,
});
export type BillingPeriodInput = z.infer<typeof billingPeriodInput>;

export const expenseInput = z
  .strictObject({
    propertyId: uuid,
    category: expenseCategory,
    spentOn: isoDate,
    amountMinor: z.number().int("Enter a whole amount.").min(1, "Enter an amount above zero."),
    currency,
    payee: z.strictObject({ name: payeeName, kind: payeeKind }),
    description: z.string().max(2000, "Use at most 2000 characters.").nullable().optional(),
    reference: z.string().max(80, "Use at most 80 characters.").nullable().optional(),
    period: billingPeriodInput.nullable().optional(),
    maintenanceTicketId: uuid.nullable().optional(),
  })
  .superRefine((body, ctx) => {
    const isBill = EXPENSE_CATEGORY_GROUP[body.category] === "bill";
    if (isBill && !body.period) {
      ctx.addIssue({
        code: "custom",
        path: ["period"],
        message: "Add the billing period this bill covers.",
      });
    }
    if (!isBill && body.period) {
      ctx.addIssue({
        code: "custom",
        path: ["period"],
        message: "Only a bill has a billing period.",
      });
    }
    if (body.period) {
      const problem = billingPeriodProblem(body.period.start, body.period.end);
      if (problem) ctx.addIssue({ code: "custom", path: ["period"], message: problem });
    }
  });
export type ExpenseInput = z.infer<typeof expenseInput>;

// ---------------------------------------------------------------------------------------------
// The form (RHF + Zod; design-tokens.md §10.3). Inputs are strings; the billing period is two days.
// ---------------------------------------------------------------------------------------------

export function isExpenseCategory(value: string): value is ExpenseCategory {
  return (expenseCategoryValues as readonly string[]).includes(value);
}

export const expenseFormSchema = z
  .object({
    propertyId: z.string(),
    category: z.string(),
    billingStart: z.string(),
    billingEnd: z.string(),
    spentOn: z.string(),
    amount: z.string(),
    currency: z.string(),
    payeeName: z.string(),
    payeeKind: payeeKind,
    ticketId: z.string(),
    description: z.string(),
    reference: z.string(),
  })
  .superRefine((values, ctx) => {
    const add = (path: string, message: string) =>
      ctx.addIssue({ code: "custom", path: [path], message });

    if (!uuid.safeParse(values.propertyId).success) {
      add("propertyId", "Choose the property this cost belongs to.");
    }
    if (!isoDate.safeParse(values.spentOn).success) {
      add("spentOn", "Choose the date the money was paid.");
    }

    const minor = parseMajorAmount(values.amount, minorDigits(values.currency));
    if (minor === null) add("amount", "Enter the amount as a number, such as 180.00.");
    else if (minor <= 0) add("amount", "Enter an amount above zero.");

    if (!currency.safeParse(values.currency).success) {
      add("currency", "Use a three-letter currency code, such as GHS.");
    }

    const name = values.payeeName.trim();
    if (name === "") add("payeeName", "Give the name of the payee.");
    else if (name.length > 120) add("payeeName", "Use at most 120 characters.");

    if (values.description.length > 2000) add("description", "Use at most 2000 characters.");
    if (values.reference.length > 80) add("reference", "Use at most 80 characters.");

    if (!isExpenseCategory(values.category)) {
      add("category", "Choose a category.");
    } else if (EXPENSE_CATEGORY_GROUP[values.category] === "bill") {
      if (values.billingStart === "" || values.billingEnd === "") {
        add("billingStart", "Add the billing period this bill covers.");
      } else {
        const problem = billingPeriodProblem(values.billingStart, values.billingEnd);
        if (problem) add("billingStart", problem);
      }
    }
  });
export type ExpenseFormValues = z.infer<typeof expenseFormSchema>;

export function toExpenseBody(values: ExpenseFormValues): ExpenseInput | null {
  const amountMinor = parseMajorAmount(values.amount, minorDigits(values.currency));
  if (amountMinor === null || amountMinor <= 0) return null;
  if (!isExpenseCategory(values.category)) return null;
  const isBill = EXPENSE_CATEGORY_GROUP[values.category] === "bill";
  return {
    propertyId: values.propertyId,
    category: values.category,
    spentOn: values.spentOn,
    amountMinor,
    currency: values.currency,
    payee: { name: values.payeeName.trim(), kind: values.payeeKind },
    description: values.description.trim() || null,
    reference: values.reference.trim() || null,
    period: isBill ? { start: values.billingStart, end: values.billingEnd } : null,
    maintenanceTicketId: values.ticketId || null,
  };
}

// ---------------------------------------------------------------------------------------------
// Responses (api.md §33)
// ---------------------------------------------------------------------------------------------

export interface Expense {
  id: string;
  propertyId: string;
  propertyName: string;
  category: ExpenseCategory;
  group: ExpenseGroup;
  spentOn: string;
  amountMinor: number;
  currency: string;
  payee: { name: string; kind: PayeeKind };
  description: string;
  reference: string;
  period: { start: string; end: string } | null;
  maintenanceTicketId: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface ExpenseCurrencyTotals {
  currency: string;
  totalMinor: number;
  byGroup: Record<ExpenseGroup, number>;
  byCategory: { category: ExpenseCategory; group: ExpenseGroup; totalMinor: number }[];
  byProperty: { propertyId: string; propertyName: string; totalMinor: number }[];
}

export interface ExpenseSummary {
  from: string;
  to: string;
  byCurrency: ExpenseCurrencyTotals[];
}
