"use client";

import { useRouter } from "next/navigation";
import { type FormEvent, startTransition, useActionState, useCallback, useState } from "react";

import type { ActionResult } from "@/lib/action-result";
import { parseMoneyInput, toMoneyInput } from "@/lib/money";
import {
  Button,
  Field,
  FieldError,
  FieldLabel,
  Input,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Textarea,
  toastManager,
} from "@superhost/ui";
import { type Ticket, ticketPriorityValues, ticketStatusValues } from "@superhost/validation";

export type TicketFormMode = "create" | "full" | "operational";

type SaveAction = (
  previous: ActionResult<{ id: string }> | null,
  formData: FormData,
) => Promise<ActionResult<{ id: string }>>;

// Constant default: react-perf (react/no-object-type-as-default-prop) flags a literal default.
const NO_PROPERTIES: { id: string; name: string }[] = [];

export function TicketForm({
  mode,
  action,
  currency,
  properties = NO_PROPERTIES,
  members,
  ticket,
  prefillPropertyId,
}: {
  mode: TicketFormMode;
  action: SaveAction;
  currency: string;
  properties?: { id: string; name: string }[];
  members?: { userId: string; name: string }[];
  ticket?: Ticket;
  prefillPropertyId?: string;
}) {
  const router = useRouter();
  const [localError, setLocalError] = useState<string | null>(null);
  const [state, formAction, pending] = useActionState<
    ActionResult<{ id: string }> | null,
    FormData
  >(async (previous, formData) => {
    const result = await action(previous, formData);
    if (result.ok) {
      if (mode === "create") {
        toastManager.add({ title: "Ticket opened", type: "success" });
        router.push(`/maintenance/${result.data.id}`);
      } else {
        toastManager.add({ title: "Ticket saved", type: "success" });
      }
    }
    return result;
  }, null);

  const defaults = {
    propertyId: prefillPropertyId ?? properties[0]?.id ?? "",
    title: ticket?.title ?? "",
    description: ticket?.description ?? "",
    priority: ticket?.priority ?? "medium",
    status: ticket?.status ?? "open",
    assignee: ticket?.assignee?.userId ?? "",
    vendorName: ticket?.vendorName ?? "",
    cost: toMoneyInput(ticket?.costMinor ?? null),
    currency: ticket?.costCurrency ?? currency,
  };

  const fieldError = (name: string) => (state && !state.ok ? state.fields?.[name] : undefined);
  const message = localError ?? (state && !state.ok ? state.error : null);

  const submit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const form = new FormData(event.currentTarget);
      const text = (key: string) => String(form.get(key) ?? "").trim();
      const title = text("title");
      if (mode !== "operational" && title === "") return setLocalError("Give the ticket a title.");
      if (mode === "create" && text("propertyId") === "") {
        return setLocalError("Choose the property this is about.");
      }
      const costRaw = text("cost");
      const costMinor = costRaw === "" ? null : parseMoneyInput(costRaw);
      if (costRaw !== "" && costMinor === null) {
        return setLocalError("Enter the cost as an amount, such as 180.00.");
      }
      const costCurrency = text("currency").toUpperCase();
      if (costMinor !== null && !/^[A-Z]{3}$/.test(costCurrency)) {
        return setLocalError("Use a three-letter currency code, such as GHS.");
      }
      setLocalError(null);

      const vendorName = text("vendorName");
      const body: Record<string, unknown> = {};
      if (mode === "create") {
        body.propertyId = text("propertyId");
        body.title = title;
        body.priority = text("priority");
        if (text("description")) body.description = text("description");
        if (members && text("assignee")) body.assigneeUserId = text("assignee");
        if (vendorName) body.vendorName = vendorName;
        if (costMinor !== null) {
          body.costMinor = costMinor;
          body.costCurrency = costCurrency;
        }
      } else {
        if (mode === "full") {
          body.title = title;
          body.description = text("description");
          body.priority = text("priority");
          if (members) body.assigneeUserId = text("assignee") || null;
        }
        body.status = text("status");
        body.vendorName = vendorName || null;
        body.costMinor = costMinor;
        body.costCurrency = costMinor === null ? null : costCurrency;
      }
      const payload = new FormData();
      payload.set("payload", JSON.stringify(body));
      startTransition(() => formAction(payload));
    },
    [formAction, members, mode],
  );

  const showTitle = mode !== "operational";

  return (
    <form noValidate onSubmit={submit} className="flex flex-col gap-6">
      <div className="grid gap-5 lg:grid-cols-2">
        {mode === "create" ? (
          <SelectBox
            label="Property"
            name="propertyId"
            defaultValue={defaults.propertyId}
            error={fieldError("propertyId")}
            options={propertyChoices(properties)}
          />
        ) : null}

        {showTitle ? (
          <Field className="lg:col-span-2">
            <FieldLabel>Title</FieldLabel>
            <Input name="title" defaultValue={defaults.title} maxLength={200} autoComplete="off" />
            {fieldError("title") ? <FieldError match>{fieldError("title")}</FieldError> : null}
          </Field>
        ) : null}

        {showTitle ? (
          <Field className="lg:col-span-2">
            <FieldLabel>Details</FieldLabel>
            <Textarea name="description" defaultValue={defaults.description} maxLength={5000} />
            {fieldError("description") ? (
              <FieldError match>{fieldError("description")}</FieldError>
            ) : null}
          </Field>
        ) : null}

        {mode !== "operational" ? (
          <SelectBox
            label="Priority"
            name="priority"
            defaultValue={defaults.priority}
            error={fieldError("priority")}
            options={PRIORITY_CHOICES}
          />
        ) : null}

        {mode !== "create" ? (
          <SelectBox
            label="Status"
            name="status"
            defaultValue={defaults.status}
            error={fieldError("status")}
            options={STATUS_CHOICES}
          />
        ) : null}

        {members ? (
          <SelectBox
            label="Assignee"
            name="assignee"
            defaultValue={defaults.assignee}
            error={fieldError("assigneeUserId")}
            options={assigneeChoices(members ?? [])}
          />
        ) : null}

        <Field>
          <FieldLabel>Vendor</FieldLabel>
          <Input
            name="vendorName"
            defaultValue={defaults.vendorName}
            maxLength={200}
            autoComplete="off"
          />
          {fieldError("vendorName") ? (
            <FieldError match>{fieldError("vendorName")}</FieldError>
          ) : null}
        </Field>

        <div className="grid grid-cols-[minmax(0,1fr)_7rem] gap-3">
          <Field>
            <FieldLabel>Cost</FieldLabel>
            <Input
              name="cost"
              inputMode="decimal"
              placeholder="180.00"
              defaultValue={defaults.cost}
            />
            {fieldError("costMinor") ? (
              <FieldError match>{fieldError("costMinor")}</FieldError>
            ) : null}
          </Field>
          <Field>
            <FieldLabel>Currency</FieldLabel>
            <Input
              name="currency"
              maxLength={3}
              defaultValue={defaults.currency}
              autoCapitalize="characters"
            />
          </Field>
        </div>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-4">
        <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
          {message}
        </div>
        <Button type="submit" loading={pending}>
          {mode === "create" ? "Open ticket" : "Save changes"}
        </Button>
      </div>
    </form>
  );
}

function SelectBox({
  label,
  name,
  defaultValue,
  error,
  options,
}: {
  label: string;
  name: string;
  defaultValue: string;
  error?: string;
  options: { value: string; label: string }[];
}) {
  return (
    <Field invalid={Boolean(error)}>
      <FieldLabel>{label}</FieldLabel>
      <Select name={name} items={options} defaultValue={defaultValue}>
        <SelectTrigger>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {options.map((option) => (
            <SelectItem key={option.value} value={option.value}>
              {option.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      {error ? <FieldError match>{error}</FieldError> : null}
    </Field>
  );
}

function capitalise(value: string): string {
  return value.charAt(0).toUpperCase() + value.slice(1);
}

const PRIORITY_CHOICES = ticketPriorityValues.map((priority) => ({
  value: priority,
  label: capitalise(priority),
}));

const TICKET_STATUS_LABEL: Record<(typeof ticketStatusValues)[number], string> = {
  open: "Open",
  in_progress: "In progress",
  waiting: "Waiting",
  resolved: "Resolved",
};

const STATUS_CHOICES = ticketStatusValues.map((status) => ({
  value: status,
  label: TICKET_STATUS_LABEL[status],
}));

function propertyChoices(properties: { id: string; name: string }[]) {
  return properties.map((property) => ({ value: property.id, label: property.name }));
}

function assigneeChoices(members: { userId: string; name: string }[]) {
  return [
    { value: "", label: "Unassigned" },
    ...members.map((member) => ({ value: member.userId, label: member.name })),
  ];
}
