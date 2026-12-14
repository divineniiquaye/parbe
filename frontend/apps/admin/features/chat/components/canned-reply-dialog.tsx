"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { useRouter } from "next/navigation";
import { startTransition, useActionState, useCallback, useEffect, useState } from "react";
import { useForm, useWatch } from "react-hook-form";

import type { ActionResult } from "@/lib/action-result";
import { bindFirst } from "@/lib/bind";
import {
  Button,
  buttonClass,
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  Field,
  FieldError,
  FieldLabel,
  Input,
  MonoLabel,
  Textarea,
  toastManager,
} from "@superhost/ui";
import {
  type ChatCannedReply,
  chatCannedReplyInput,
  type ChatCannedReplyValues,
} from "@superhost/validation";

import { createCannedReplyAction, updateCannedReplyAction } from "../actions";

/*
 * The canned-reply editor (design-tokens.md §8.8): title (1..80), body (1..2000), character
 * counters and the shared server-action form. Staff insert a canned reply from the thread composer.
 */

const SERVER_FIELDS: Record<string, keyof ChatCannedReplyValues | undefined> = {
  title: "title",
  body: "body",
};

export function CannedReplyDialog({
  reply,
  trigger,
}: {
  reply?: ChatCannedReply;
  trigger: string;
}) {
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const action = reply ? bindFirst(updateCannedReplyAction, reply.id) : createCannedReplyAction;

  const { register, control, handleSubmit, reset, setError, formState } =
    useForm<ChatCannedReplyValues>({
      resolver: zodResolver(chatCannedReplyInput),
      defaultValues: { title: reply?.title ?? "", body: reply?.body ?? "" },
      mode: "onTouched",
    });

  const [state, formAction, pending] = useActionState<
    ActionResult<{ id: string }> | null,
    FormData
  >(async (previous, formData) => {
    const result = await action(previous, formData);
    if (result.ok) {
      setOpen(false);
      toastManager.add({
        title: reply ? "Canned reply saved" : "Canned reply added",
        type: "success",
      });
      router.refresh();
    }
    return result;
  }, null);

  const title = useWatch({ control, name: "title" });
  const body = useWatch({ control, name: "body" });

  useEffect(() => {
    if (!state || state.ok || !state.fields) return;
    for (const [name, message] of Object.entries(state.fields)) {
      const field = SERVER_FIELDS[name];
      if (field) setError(field, { message });
    }
  }, [setError, state]);

  const onOpenChange = useCallback(
    (next: boolean) => {
      setOpen(next);
      if (next) reset({ title: reply?.title ?? "", body: reply?.body ?? "" });
    },
    [reply, reset],
  );

  function submit(values: ChatCannedReplyValues) {
    const data = new FormData();
    data.set("payload", JSON.stringify(values));
    startTransition(() => formAction(data));
  }

  const serverError = state && !state.ok ? state.error : null;

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogTrigger className={buttonClass({ variant: "ghost", size: "sm" })}>
        {trigger}
      </DialogTrigger>
      <DialogContent className="max-h-[calc(100dvh-2rem)] max-w-xl overflow-y-auto">
        <DialogTitle>{reply ? "Edit canned reply" : "New canned reply"}</DialogTitle>
        <DialogDescription>
          Canned replies are ready-made answers staff insert into the composer with one pick.
        </DialogDescription>

        <form noValidate onSubmit={handleSubmit(submit)} className="mt-6 flex flex-col gap-5">
          <Field invalid={Boolean(formState.errors.title)}>
            <div className="flex flex-wrap items-baseline justify-between gap-2">
              <FieldLabel>Title</FieldLabel>
              <MonoLabel>{title?.length ?? 0}/80</MonoLabel>
            </div>
            <Input maxLength={80} {...register("title")} />
            <FieldError match>{formState.errors.title?.message}</FieldError>
          </Field>

          <Field invalid={Boolean(formState.errors.body)}>
            <div className="flex flex-wrap items-baseline justify-between gap-2">
              <FieldLabel>Reply</FieldLabel>
              <MonoLabel>{body?.length ?? 0}/2000</MonoLabel>
            </div>
            <Textarea maxLength={2000} {...register("body")} />
            {formState.errors.body ? (
              <FieldError match>{formState.errors.body.message}</FieldError>
            ) : null}
          </Field>

          {serverError ? (
            <p role="alert" className="m-0 font-sans text-body-sm text-danger">
              {serverError}
            </p>
          ) : null}

          <div className="flex flex-wrap justify-end gap-3">
            <DialogClose className={buttonClass({ variant: "ghost" })}>Cancel</DialogClose>
            <Button type="submit" loading={pending}>
              Save
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
