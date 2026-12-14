"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { useRouter } from "next/navigation";
import { startTransition, useActionState, useCallback, useEffect, useState } from "react";
import { useController, useForm, useWatch } from "react-hook-form";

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
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  MonoLabel,
  Switch,
  Textarea,
  toastManager,
} from "@superhost/ui";
import {
  type ChatBotAnswer,
  chatBotAnswerInput,
  type ChatBotAnswerValues,
} from "@superhost/validation";

import { createBotAnswerAction, updateBotAnswerAction } from "../actions";

/*
 * The quick-question editor (design-tokens.md §8.8): question (1..120), answer (1..1000), an active
 * Switch, character counters, and a server action that returns `{ ok, data | error }`. The dialog is
 * shared by create and edit; position is changed with the row's Up/Down buttons instead.
 */

const SERVER_FIELDS: Record<string, keyof ChatBotAnswerValues | undefined> = {
  question: "question",
  answer: "answer",
  active: "active",
};

export function BotAnswerDialog({ answer, trigger }: { answer?: ChatBotAnswer; trigger: string }) {
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const action = answer ? bindFirst(updateBotAnswerAction, answer.id) : createBotAnswerAction;

  const { register, control, handleSubmit, reset, setError, formState } =
    useForm<ChatBotAnswerValues>({
      resolver: zodResolver(chatBotAnswerInput),
      defaultValues: {
        question: answer?.question ?? "",
        answer: answer?.answer ?? "",
        active: answer?.active ?? true,
      },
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
        title: answer ? "Quick question saved" : "Quick question added",
        type: "success",
      });
      router.refresh();
    }
    return result;
  }, null);

  const active = useController({ control, name: "active" });
  const question = useWatch({ control, name: "question" });
  const reply = useWatch({ control, name: "answer" });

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
      if (next) {
        reset({
          question: answer?.question ?? "",
          answer: answer?.answer ?? "",
          active: answer?.active ?? true,
        });
      }
    },
    [answer, reset],
  );

  function submit(values: ChatBotAnswerValues) {
    const data = new FormData();
    data.set("payload", JSON.stringify({ ...values, active: values.active ?? true }));
    startTransition(() => formAction(data));
  }

  const serverError = state && !state.ok ? state.error : null;

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogTrigger className={buttonClass({ variant: "ghost", size: "sm" })}>
        {trigger}
      </DialogTrigger>
      <DialogContent className="max-h-[calc(100dvh-2rem)] max-w-xl overflow-y-auto">
        <DialogTitle>{answer ? "Edit quick question" : "New quick question"}</DialogTitle>
        <DialogDescription>
          Quick questions appear under the website chat greeting. A visitor taps one to see its
          answer from the bot.
        </DialogDescription>

        <form noValidate onSubmit={handleSubmit(submit)} className="mt-6 flex flex-col gap-5">
          <Field invalid={Boolean(formState.errors.question)}>
            <div className="flex flex-wrap items-baseline justify-between gap-2">
              <FieldLabel>Question</FieldLabel>
              <MonoLabel>{question?.length ?? 0}/120</MonoLabel>
            </div>
            <Input maxLength={120} {...register("question")} />
            <FieldDescription>For example, What time is check-in?</FieldDescription>
            {formState.errors.question ? (
              <FieldError match>{formState.errors.question.message}</FieldError>
            ) : null}
          </Field>

          <Field invalid={Boolean(formState.errors.answer)}>
            <div className="flex flex-wrap items-baseline justify-between gap-2">
              <FieldLabel>Answer</FieldLabel>
              <MonoLabel>{reply?.length ?? 0}/1000</MonoLabel>
            </div>
            <Textarea maxLength={1000} {...register("answer")} />
            {formState.errors.answer ? (
              <FieldError match>{formState.errors.answer.message}</FieldError>
            ) : null}
          </Field>

          <Field className="flex flex-row items-center justify-between gap-4">
            <div className="min-w-0">
              <FieldLabel>Active</FieldLabel>
              <FieldDescription>
                Inactive questions stay here but are not offered in the chat.
              </FieldDescription>
            </div>
            <Switch
              checked={active.field.value}
              onCheckedChange={active.field.onChange}
              aria-label="Active"
            />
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
