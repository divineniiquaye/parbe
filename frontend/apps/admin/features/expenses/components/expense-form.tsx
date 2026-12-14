"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { useRouter } from "next/navigation";
import { type MouseEvent, startTransition, useActionState, useCallback, useEffect } from "react";
import { type Control, useController, useForm, useWatch } from "react-hook-form";

import type { ActionResult } from "@/lib/action-result";
import { useSelectChange } from "@/lib/select-change";
import {
  Button,
  DatePicker,
  DateRangePicker,
  type DateRangeValue,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  Select,
  SelectContent,
  SelectGroup,
  SelectGroupLabel,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Textarea,
  toastManager,
} from "@superhost/ui";
import {
  type Expense,
  EXPENSE_CATEGORY_GROUP,
  EXPENSE_CATEGORY_LABEL,
  EXPENSE_CURRENCIES,
  EXPENSE_GROUP_LABEL,
  EXPENSE_PERIOD_MAX_DAYS,
  expenseCategoriesIn,
  type ExpenseCategory,
  expenseCategoryValues,
  expenseFormSchema,
  type ExpenseFormValues,
  type ExpenseGroup,
  isExpenseCategory,
  toExpenseBody,
} from "@superhost/validation";

import { expenseFormDefaults, type ExpensePrefill } from "../form";

export type ExpenseSaveAction = (
  previous: ActionResult<{ id: string }> | null,
  formData: FormData,
) => Promise<ActionResult<{ id: string }>>;

export interface ExpenseChoice {
  id: string;
  name: string;
}

export interface TicketChoice {
  id: string;
  title: string;
  property: { id: string };
}

// Constant choice lists: a module constant keeps JSX props free of literals (react-perf).
const GROUPS: readonly ExpenseGroup[] = ["bill", "repair", "supply", "other"];
const CATEGORY_ITEMS = expenseCategoryValues.map((category) => ({
  value: category,
  label: EXPENSE_CATEGORY_LABEL[category],
}));
const BILLING_NAMES = { from: "billingStart", to: "billingEnd" };
const BILLING_LABELS = { from: "First day", to: "Last day" };
const BILLING_ID = "expense-billing-period";
const PAYEE_KINDS = [
  { value: "vendor", label: "Vendor" },
  { value: "person", label: "Person" },
] as const;

function propertyChoices(properties: ExpenseChoice[]) {
  return properties.map((property) => ({ value: property.id, label: property.name }));
}

function Refusal({ message }: { message: string | undefined }) {
  return message ? <p className="m-0 font-sans text-body-sm text-danger">{message}</p> : null;
}

function billingRange(first: string, last: string): DateRangeValue | null {
  return first !== "" && last !== "" ? { from: first, to: last } : null;
}

function setServerError(
  setError: (name: keyof ExpenseFormValues, error: { message: string }) => void,
  fields: Record<string, string>,
) {
  for (const [name, message] of Object.entries(fields)) {
    setError(name as keyof ExpenseFormValues, { message });
  }
}

export function ExpenseForm({
  mode,
  action,
  expense,
  prefill,
  properties,
  tickets,
  defaultCurrency,
  today,
  onDone,
}: {
  mode: "create" | "edit";
  action: ExpenseSaveAction;
  expense?: Expense;
  prefill?: ExpensePrefill;
  properties: ExpenseChoice[];
  tickets: TicketChoice[];
  defaultCurrency: string;
  today: string;
  onDone: () => void;
}) {
  const router = useRouter();
  const {
    register,
    control,
    handleSubmit,
    setError,
    setValue,
    getValues,
    formState: { errors },
  } = useForm<ExpenseFormValues>({
    resolver: zodResolver(expenseFormSchema),
    defaultValues: expenseFormDefaults({
      expense,
      prefill,
      propertyIds: properties.map((property) => property.id),
      defaultCurrency,
      today,
    }),
    mode: "onTouched",
  });

  const [state, formAction, pending] = useActionState<
    ActionResult<{ id: string }> | null,
    FormData
  >(async (previous, formData) => {
    const result = await action(previous, formData);
    if (result.ok) {
      toastManager.add({
        title: mode === "create" ? "Expense added" : "Expense saved",
        type: "success",
      });
      onDone();
      router.refresh();
    }
    return result;
  }, null);

  // A refusal that names a field lands on that field; anything else stays in the form's message bar.
  useEffect(() => {
    if (!state || state.ok || !state.fields) return;
    setServerError(setError, state.fields);
  }, [setError, state]);

  const category = useWatch({ control, name: "category" });
  const isBill = isExpenseCategory(category) && EXPENSE_CATEGORY_GROUP[category] === "bill";

  // Moving the cost to another property drops a ticket that belongs to the old one.
  const onPropertyChange = useCallback(
    (propertyId: string) => {
      const ticketId = getValues("ticketId");
      const known = tickets.find((ticket) => ticket.id === ticketId);
      if (known && known.property.id !== propertyId) setValue("ticketId", "");
    },
    [getValues, setValue, tickets],
  );

  function submit(values: ExpenseFormValues) {
    const body = toExpenseBody(values);
    if (!body) {
      setError("amount", { message: "Enter an amount above zero." });
      return;
    }
    const data = new FormData();
    data.set("payload", JSON.stringify(body));
    startTransition(() => formAction(data));
  }

  const serverError = state && !state.ok ? state.error : null;

  return (
    <form noValidate onSubmit={handleSubmit(submit)} className="mt-6 flex flex-col gap-5">
      <PropertyField
        control={control}
        properties={properties}
        onPropertyChange={onPropertyChange}
      />
      <CategoryField control={control} />

      {isBill ? (
        <BillingPeriodField control={control} message={errors.billingStart?.message} />
      ) : null}

      <div className="grid grid-cols-1 gap-5 sm:grid-cols-2">
        <DateField control={control} message={errors.spentOn?.message} />
        <div className="grid grid-cols-[minmax(0,1fr)_8rem] items-start gap-3">
          <Field invalid={Boolean(errors.amount)}>
            <FieldLabel>Amount</FieldLabel>
            <Input inputMode="decimal" placeholder="180.00" {...register("amount")} />
            {errors.amount ? <FieldError match>{errors.amount.message}</FieldError> : null}
          </Field>
          <CurrencyField control={control} defaultCurrency={defaultCurrency} />
        </div>
      </div>

      <Field invalid={Boolean(errors.payeeName)}>
        <FieldLabel>Payee</FieldLabel>
        <div className="flex flex-col gap-3 sm:flex-row sm:items-start">
          <div className="min-w-0 flex-1">
            <Input
              maxLength={120}
              autoComplete="off"
              placeholder="Name of the vendor or person"
              {...register("payeeName")}
            />
            {errors.payeeName ? <FieldError match>{errors.payeeName.message}</FieldError> : null}
          </div>
          <PayeeKindField control={control} />
        </div>
      </Field>

      <TicketField control={control} tickets={tickets} />

      <Field invalid={Boolean(errors.description)}>
        <FieldLabel>Description</FieldLabel>
        <Textarea maxLength={2000} {...register("description")} />
        <FieldDescription>Optional.</FieldDescription>
        {errors.description ? <FieldError match>{errors.description.message}</FieldError> : null}
      </Field>

      <Field invalid={Boolean(errors.reference)}>
        <FieldLabel>Invoice or receipt number</FieldLabel>
        <Input maxLength={80} autoComplete="off" {...register("reference")} />
        {errors.reference ? <FieldError match>{errors.reference.message}</FieldError> : null}
      </Field>

      <div className="flex flex-col-reverse gap-4 sm:flex-row sm:items-center sm:justify-between">
        <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
          {serverError}
        </div>
        <div className="flex flex-wrap justify-end gap-3">
          <Button type="button" variant="ghost" onClick={onDone}>
            Cancel
          </Button>
          <Button type="submit" loading={pending}>
            Save
          </Button>
        </div>
      </div>
    </form>
  );
}

function PropertyField({
  control,
  properties,
  onPropertyChange,
}: {
  control: Control<ExpenseFormValues>;
  properties: ExpenseChoice[];
  onPropertyChange: (propertyId: string) => void;
}) {
  const { field, fieldState } = useController({ control, name: "propertyId" });
  const change = useCallback(
    (value: string) => {
      field.onChange(value);
      onPropertyChange(value);
    },
    [field, onPropertyChange],
  );
  const onValueChange = useSelectChange(change);
  return (
    <Field invalid={fieldState.invalid}>
      <FieldLabel>Property</FieldLabel>
      <Select items={propertyChoices(properties)} value={field.value} onValueChange={onValueChange}>
        <SelectTrigger>
          <SelectValue placeholder="Choose a property" />
        </SelectTrigger>
        <SelectContent>
          {propertyChoices(properties).map((item) => (
            <SelectItem key={item.value} value={item.value}>
              {item.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      {fieldState.error ? <FieldError match>{fieldState.error.message}</FieldError> : null}
    </Field>
  );
}

function CategoryField({ control }: { control: Control<ExpenseFormValues> }) {
  const { field, fieldState } = useController({ control, name: "category" });
  const onValueChange = useSelectChange(field.onChange);
  return (
    <Field invalid={fieldState.invalid}>
      <FieldLabel>Category</FieldLabel>
      <Select items={CATEGORY_ITEMS} value={field.value} onValueChange={onValueChange}>
        <SelectTrigger>
          <SelectValue placeholder="Choose a category" />
        </SelectTrigger>
        <SelectContent>
          {GROUPS.map((group) => (
            <SelectGroup key={group}>
              <SelectGroupLabel>{EXPENSE_GROUP_LABEL[group]}</SelectGroupLabel>
              {expenseCategoriesIn(group).map((category: ExpenseCategory) => (
                <SelectItem key={category} value={category}>
                  {EXPENSE_CATEGORY_LABEL[category]}
                </SelectItem>
              ))}
            </SelectGroup>
          ))}
        </SelectContent>
      </Select>
      {fieldState.error ? <FieldError match>{fieldState.error.message}</FieldError> : null}
    </Field>
  );
}

function BillingPeriodField({
  control,
  message,
}: {
  control: Control<ExpenseFormValues>;
  message: string | undefined;
}) {
  const start = useController({ control, name: "billingStart" });
  const end = useController({ control, name: "billingEnd" });
  const { onChange: setStart } = start.field;
  const { onChange: setEnd } = end.field;
  const change = useCallback(
    (next: DateRangeValue | null) => {
      setStart(next?.from ?? "");
      setEnd(next?.to ?? "");
    },
    [setStart, setEnd],
  );
  return (
    <Field invalid={Boolean(message)}>
      <FieldLabel htmlFor={BILLING_ID}>Billing period</FieldLabel>
      <DateRangePicker
        id={BILLING_ID}
        label="Billing period"
        names={BILLING_NAMES}
        labels={BILLING_LABELS}
        value={billingRange(start.field.value, end.field.value)}
        onChange={change}
        minNights={1}
        maxNights={EXPENSE_PERIOD_MAX_DAYS}
        unit="day"
        invalid={Boolean(message)}
      />
      <FieldDescription>Use the first and last day this bill covers.</FieldDescription>
      <Refusal message={message} />
    </Field>
  );
}

const DATE_PAID_ID = "expense-date-paid";

function DateField({
  control,
  message,
}: {
  control: Control<ExpenseFormValues>;
  message: string | undefined;
}) {
  const { field } = useController({ control, name: "spentOn" });
  const { onChange } = field;
  return (
    <Field invalid={Boolean(message)}>
      <FieldLabel htmlFor={DATE_PAID_ID}>Date paid</FieldLabel>
      <DatePicker
        id={DATE_PAID_ID}
        label="Date paid"
        value={field.value === "" ? null : field.value}
        onChange={onChange}
        invalid={Boolean(message)}
      />
      <Refusal message={message} />
    </Field>
  );
}

function CurrencyField({
  control,
  defaultCurrency,
}: {
  control: Control<ExpenseFormValues>;
  defaultCurrency: string;
}) {
  const { field } = useController({ control, name: "currency" });
  const onValueChange = useSelectChange(field.onChange);
  const items = currencyChoices(field.value, defaultCurrency);
  return (
    <Field>
      <FieldLabel>Currency</FieldLabel>
      <Select items={items} value={field.value} onValueChange={onValueChange}>
        <SelectTrigger>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {items.map((item) => (
            <SelectItem key={item.value} value={item.value}>
              {item.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Field>
  );
}

function currencyChoices(
  current: string,
  defaultCurrency: string,
): { value: string; label: string }[] {
  const codes = [defaultCurrency, ...EXPENSE_CURRENCIES, current].filter(
    (code, index, all) => code !== "" && all.indexOf(code) === index,
  );
  return codes.map((code) => ({ value: code, label: code }));
}

function PayeeKindField({ control }: { control: Control<ExpenseFormValues> }) {
  const { field } = useController({ control, name: "payeeKind" });
  const { onChange } = field;
  const choose = useCallback(
    (event: MouseEvent<HTMLButtonElement>) => onChange(event.currentTarget.dataset.kind ?? ""),
    [onChange],
  );
  return (
    <div
      role="radiogroup"
      aria-label="Payee type"
      className="inline-flex shrink-0 gap-1 self-start rounded-pill bg-mist p-1"
    >
      {PAYEE_KINDS.map((option) => {
        const checked = field.value === option.value;
        return (
          <button
            key={option.value}
            type="button"
            role="radio"
            aria-checked={checked}
            data-kind={option.value}
            onClick={choose}
            className="inline-flex min-h-11 cursor-pointer items-center rounded-pill px-4 font-sans text-body-sm font-medium text-slate transition-colors duration-fast hover:text-ink aria-checked:bg-ink aria-checked:text-paper focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay motion-reduce:transition-none"
          >
            {option.label}
          </button>
        );
      })}
    </div>
  );
}

function ticketChoices(tickets: TicketChoice[], propertyId: string, current: string) {
  const options = tickets
    .filter((ticket) => ticket.property.id === propertyId)
    .map((ticket) => ({ value: ticket.id, label: ticket.title }));
  const fallback =
    current !== "" && !tickets.some((ticket) => ticket.id === current)
      ? [{ value: current, label: "Linked ticket" }]
      : [];
  return [{ value: "", label: "No linked ticket" }, ...options, ...fallback];
}

function TicketField({
  control,
  tickets,
}: {
  control: Control<ExpenseFormValues>;
  tickets: TicketChoice[];
}) {
  const { field } = useController({ control, name: "ticketId" });
  const propertyId = useWatch({ control, name: "propertyId" });
  const onValueChange = useSelectChange(field.onChange);
  const items = ticketChoices(tickets, propertyId, field.value);
  return (
    <Field>
      <FieldLabel>Linked ticket</FieldLabel>
      <Select items={items} value={field.value} onValueChange={onValueChange}>
        <SelectTrigger>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {items.map((item) => (
            <SelectItem key={item.value} value={item.value}>
              {item.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Field>
  );
}
