"use client";

import { useRouter } from "next/navigation";
import { type ChangeEvent, type FormEvent, useCallback, useState, useTransition } from "react";

import { Button, toastManager } from "@superhost/ui";

import { reportCleaningIssueAction } from "../actions";

export function ReportIssueDialog({ taskId }: { taskId: string }) {
  const router = useRouter();
  const [note, setNote] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [pending, startTransition] = useTransition();

  const submit = useCallback(() => {
    startTransition(async () => {
      const result = await reportCleaningIssueAction(taskId, note);
      if (result.ok) {
        toastManager.add({
          title: "Issue reported",
          description: "A maintenance ticket is open for it.",
          type: "success",
        });
        router.push(`/maintenance/${result.data.ticketId}`);
      } else {
        setError(result.error);
      }
    });
  }, [note, router, taskId]);

  const onSubmit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      submit();
    },
    [submit],
  );
  const onNoteChange = useCallback((event: ChangeEvent<HTMLTextAreaElement>) => {
    setNote(event.target.value);
  }, []);

  return (
    <form className="mt-6 flex flex-col gap-4" onSubmit={onSubmit}>
      <label className="flex flex-col gap-2 font-sans text-body-sm font-medium text-ink">
        What is wrong?
        <textarea
          value={note}
          onChange={onNoteChange}
          rows={4}
          maxLength={2000}
          required
          className="w-full rounded-btn-sm border-[1.5px] border-taupe bg-mist px-3 py-2.5 font-sans text-body font-normal text-ink focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay"
        />
      </label>
      <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
        {error}
      </div>
      <div className="flex flex-wrap justify-end gap-3">
        <Button type="submit" variant="danger" loading={pending}>
          Report issue
        </Button>
      </div>
    </form>
  );
}
