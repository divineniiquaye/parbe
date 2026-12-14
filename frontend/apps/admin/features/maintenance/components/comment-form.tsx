"use client";

import { type FormEvent, startTransition, useActionState, useCallback, useRef } from "react";

import type { ActionResult } from "@/lib/action-result";
import { Button, toastManager } from "@superhost/ui";

export function CommentForm({
  action,
}: {
  action: (
    previous: ActionResult<{ id: string }> | null,
    formData: FormData,
  ) => Promise<ActionResult<{ id: string }>>;
}) {
  const formRef = useRef<HTMLFormElement>(null);
  const [state, formAction, pending] = useActionState<
    ActionResult<{ id: string }> | null,
    FormData
  >(async (previous, formData) => {
    const result = await action(previous, formData);
    if (result.ok) {
      formRef.current?.reset();
      toastManager.add({ title: "Comment posted", type: "success" });
    }
    return result;
  }, null);

  const submit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const form = new FormData(event.currentTarget);
      const body = String(form.get("body") ?? "").trim();
      if (body === "") {
        toastManager.add({ title: "Write a comment first", type: "error" });
        return;
      }
      const payload = new FormData();
      payload.set("payload", JSON.stringify({ body }));
      startTransition(() => formAction(payload));
    },
    [formAction],
  );

  const error = state && !state.ok ? state.error : null;

  return (
    <form ref={formRef} noValidate onSubmit={submit} className="flex flex-col gap-4">
      <label className="flex flex-col gap-2 font-sans text-body-sm font-medium text-ink">
        Add a comment
        <textarea
          name="body"
          rows={3}
          maxLength={5000}
          className="w-full rounded-btn-sm border-[1.5px] border-taupe bg-mist px-3 py-2.5 font-sans text-body font-normal text-ink focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay"
        />
      </label>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p aria-live="polite" className="m-0 font-sans text-body-sm text-danger">
          {error}
        </p>
        <Button type="submit" variant="ghost" loading={pending}>
          Post comment
        </Button>
      </div>
    </form>
  );
}
