"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { useRouter } from "next/navigation";
import { startTransition, useActionState, useCallback, useEffect } from "react";
import { useForm } from "react-hook-form";

import type { ActionResult } from "@/lib/action-result";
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
  Textarea,
} from "@superhost/ui";
import { guestLiftInput, type GuestLiftInput } from "@superhost/validation";

import { liftGuestRestrictionAction } from "../actions";
import type { Restriction } from "../types";

/*
 * Lift one active restriction (design-tokens.md §8.8). The reason is required and kept on the
 * record; the server action returns `{ ok, data | error }` and refreshes the guest page.
 */
export function LiftRestrictionDialog({
  guestKey,
  restrictionId,
  hidden = false,
}: {
  guestKey: string;
  restrictionId: string;
  hidden?: boolean;
}) {
  const router = useRouter();
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors },
  } = useForm<GuestLiftInput>({
    resolver: zodResolver(guestLiftInput),
    defaultValues: { reason: "" },
    mode: "onTouched",
  });
  const [state, formAction, pending] = useActionState<ActionResult<Restriction> | null, FormData>(
    async (previous, formData) =>
      liftGuestRestrictionAction(guestKey, restrictionId, previous, formData),
    null,
  );

  const onOpenChange = useCallback(
    (open: boolean) => {
      // On close, the page re-reads the guest: the header actions and the history change.
      if (!open) router.refresh();
    },
    [router],
  );

  useEffect(() => {
    if (!state || state.ok || !state.fields) return;
    if (state.fields.reason) setError("reason", { message: state.fields.reason });
  }, [setError, state]);

  function submit(values: GuestLiftInput) {
    const payload = new FormData();
    payload.set("payload", JSON.stringify(values));
    startTransition(() => formAction(payload));
  }

  const serverError = state && !state.ok ? state.error : null;

  return (
    <Dialog onOpenChange={onOpenChange}>
      <DialogTrigger
        className={buttonClass({
          variant: "ghost",
          size: "sm",
          className: hidden ? "hidden" : undefined,
        })}
      >
        Lift restriction
      </DialogTrigger>
      <DialogContent className="max-h-[calc(100dvh-2rem)] max-w-xl overflow-y-auto">
        <DialogTitle>Lift restriction</DialogTitle>
        <DialogDescription>
          Lifting a restriction lets this guest send new booking requests again.
        </DialogDescription>

        {state?.ok ? (
          <div className="mt-6 flex flex-col gap-5">
            <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-ink">
              Restriction lifted. The guest can send new booking requests again.
            </p>
            <div className="flex justify-end">
              <DialogClose className={buttonClass({ size: "sm" })}>Done</DialogClose>
            </div>
          </div>
        ) : (
          <form noValidate onSubmit={handleSubmit(submit)} className="mt-6 flex flex-col gap-5">
            <Field invalid={Boolean(errors.reason)}>
              <FieldLabel>Reason</FieldLabel>
              <Textarea maxLength={500} {...register("reason")} />
              <p className="m-0 font-sans text-body-sm text-slate">
                Kept on the restriction record. The guest is not told it.
              </p>
              {errors.reason ? <FieldError match>{errors.reason.message}</FieldError> : null}
            </Field>

            <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
              {serverError}
            </div>

            <div className="flex flex-wrap justify-end gap-3">
              <Button type="submit" loading={pending}>
                Lift restriction
              </Button>
            </div>
          </form>
        )}
      </DialogContent>
    </Dialog>
  );
}
