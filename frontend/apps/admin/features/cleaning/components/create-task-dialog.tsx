"use client";

import { useRouter } from "next/navigation";
import { type FormEvent, startTransition, useActionState, useCallback, useState } from "react";

import type { ActionResult } from "@/lib/action-result";
import {
  Button,
  buttonClass,
  DatePicker,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  Field,
  FieldLabel,
  type IsoDate,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  toastManager,
} from "@superhost/ui";

import { createCleaningTaskAction } from "../actions";

export interface CleanerOption {
  userId: string;
  name: string;
}

export function CreateTaskDialog({
  properties,
  cleaners,
  defaultDate,
}: {
  properties: { id: string; name: string }[];
  cleaners: CleanerOption[];
  defaultDate: string;
}) {
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const [day, setDay] = useState<IsoDate | null>(defaultDate);
  const [state, formAction, pending] = useActionState<
    ActionResult<{ id: string }> | null,
    FormData
  >(async (previous, formData) => {
    const result = await createCleaningTaskAction(previous, formData);
    if (result.ok) {
      setOpen(false);
      toastManager.add({ title: "Clean added", type: "success" });
      router.refresh();
    }
    return result;
  }, null);

  const submit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const form = new FormData(event.currentTarget);
      const propertyId = String(form.get("propertyId") ?? "");
      const scheduledFor = String(form.get("scheduledFor") ?? "");
      if (!propertyId || !scheduledFor) return setLocalError("Choose a property and a date.");
      setLocalError(null);
      const assignee = String(form.get("assigneeUserId") ?? "");
      const notes = String(form.get("notes") ?? "").trim();
      const payload = new FormData();
      payload.set(
        "payload",
        JSON.stringify({
          propertyId,
          scheduledFor,
          ...(assignee ? { assigneeUserId: assignee } : {}),
          ...(notes ? { notes } : {}),
        }),
      );
      startTransition(() => formAction(payload));
    },
    [formAction],
  );

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger className={buttonClass({ size: "sm" })}>Add a clean</DialogTrigger>
      <DialogContent className="max-w-xl">
        <DialogTitle>Add a clean</DialogTitle>
        <DialogDescription>
          For a clean the checkout did not create. Its checklist is copied from the property.
        </DialogDescription>
        <form noValidate onSubmit={submit} className="mt-6 flex flex-col gap-5">
          <Field>
            <FieldLabel>Property</FieldLabel>
            <Select
              name="propertyId"
              items={propertyChoices(properties)}
              defaultValue={properties[0]?.id ?? ""}
            >
              <SelectTrigger>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {properties.map((property) => (
                  <SelectItem key={property.id} value={property.id}>
                    {property.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </Field>
          <div className="grid grid-cols-1 gap-5 sm:grid-cols-2">
            <Field>
              <FieldLabel htmlFor="clean-date">Date</FieldLabel>
              <DatePicker
                id="clean-date"
                label="Date"
                name="scheduledFor"
                value={day}
                onChange={setDay}
              />
            </Field>
            <Field>
              <FieldLabel>Cleaner</FieldLabel>
              <Select name="assigneeUserId" items={cleanerChoices(cleaners)} defaultValue="">
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="">Unassigned</SelectItem>
                  {cleaners.map((cleaner) => (
                    <SelectItem key={cleaner.userId} value={cleaner.userId}>
                      {cleaner.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </Field>
          </div>
          <Field>
            <FieldLabel>Notes</FieldLabel>
            <textarea name="notes" rows={3} maxLength={2000} className={textareaClass} />
          </Field>
          <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
            {localError ?? (state && !state.ok ? state.error : null)}
          </div>
          <div className="flex justify-end">
            <Button type="submit" loading={pending}>
              Add clean
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function propertyChoices(properties: { id: string; name: string }[]) {
  return properties.map((property) => ({ value: property.id, label: property.name }));
}

function cleanerChoices(cleaners: CleanerOption[]) {
  return [
    { value: "", label: "Unassigned" },
    ...cleaners.map((cleaner) => ({ value: cleaner.userId, label: cleaner.name })),
  ];
}

const textareaClass =
  "w-full rounded-btn-sm border-[1.5px] border-taupe bg-mist px-3 py-2.5 font-sans text-body text-ink focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay";
