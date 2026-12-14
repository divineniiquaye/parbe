"use client";

import { startTransition, useActionState, useCallback } from "react";

import type { ActionResult } from "@/lib/action-result";
import {
  Button,
  Field,
  FieldLabel,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@superhost/ui";

export function AssignSelect({
  current,
  cleaners,
  action,
}: {
  current: string | null;
  cleaners: { userId: string; name: string }[];
  action: (previous: ActionResult | null, formData: FormData) => Promise<ActionResult>;
}) {
  const [state, formAction, pending] = useActionState<ActionResult | null, FormData>(action, null);

  const submit = useCallback(
    (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const form = new FormData(event.currentTarget);
      const value = String(form.get("assigneeUserId") ?? "");
      const payload = new FormData();
      payload.set("payload", JSON.stringify({ assigneeUserId: value || null }));
      startTransition(() => formAction(payload));
    },
    [formAction],
  );

  return (
    <form onSubmit={submit} className="flex flex-col gap-3 sm:flex-row sm:items-end">
      <Field className="min-w-0 flex-1">
        <FieldLabel>Cleaner</FieldLabel>
        <Select name="assigneeUserId" items={cleanerChoices(cleaners)} defaultValue={current ?? ""}>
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
      <Button type="submit" variant="ghost" loading={pending}>
        Save cleaner
      </Button>
      <p aria-live="polite" className="m-0 font-sans text-body-sm text-danger">
        {state && !state.ok ? state.error : null}
      </p>
    </form>
  );
}

function cleanerChoices(cleaners: { userId: string; name: string }[]) {
  return [
    { value: "", label: "Unassigned" },
    ...cleaners.map((cleaner) => ({ value: cleaner.userId, label: cleaner.name })),
  ];
}
