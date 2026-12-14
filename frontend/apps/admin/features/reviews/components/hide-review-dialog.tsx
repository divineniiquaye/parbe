"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { useRouter } from "next/navigation";
import { startTransition, useActionState, useCallback, useEffect, useState } from "react";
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
import { reviewHideInput, type ReviewHideValues, type StaffReview } from "@superhost/validation";

import { hideReviewAction } from "../actions";

/*
 * Hide one review (design-tokens.md §8.8, api.md §25.1). The reason is required (3..500) and kept
 * on the review; the website stops showing it and it leaves the average. The dialog and the server
 * action check the same schema, so a short reason never reaches the API.
 *
 * The dialog stays mounted while the row's status changes (the action revalidates the list), so its
 * success panel survives the refresh; the form remounts on each open, so a later hide starts clean.
 */
function HideReviewForm({ reviewId }: { reviewId: string }) {
  const {
    register,
    handleSubmit,
    setError,
    formState: { errors },
  } = useForm<ReviewHideValues>({
    resolver: zodResolver(reviewHideInput),
    defaultValues: { reason: "" },
    mode: "onTouched",
  });
  const [state, formAction, pending] = useActionState<ActionResult<StaffReview> | null, FormData>(
    async (previous, formData) => hideReviewAction(reviewId, previous, formData),
    null,
  );

  useEffect(() => {
    if (!state || state.ok || !state.fields) return;
    if (state.fields.reason) setError("reason", { message: state.fields.reason });
  }, [setError, state]);

  function submit(values: ReviewHideValues) {
    const payload = new FormData();
    payload.set("payload", JSON.stringify(values));
    startTransition(() => formAction(payload));
  }

  if (state?.ok) {
    return (
      <div className="mt-6 flex flex-col gap-5">
        <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-ink">
          Review hidden. The website no longer shows it.
        </p>
        <div className="flex justify-end">
          <DialogClose className={buttonClass({ size: "sm" })}>Done</DialogClose>
        </div>
      </div>
    );
  }

  const serverError = state && !state.ok ? state.error : null;

  return (
    <form noValidate onSubmit={handleSubmit(submit)} className="mt-6 flex flex-col gap-5">
      <Field invalid={Boolean(errors.reason)}>
        <FieldLabel>Reason</FieldLabel>
        <Textarea maxLength={500} {...register("reason")} />
        <p className="m-0 font-sans text-body-sm text-slate">
          Kept on the review. The guest is not told why.
        </p>
        {errors.reason ? <FieldError match>{errors.reason.message}</FieldError> : null}
      </Field>

      <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
        {serverError}
      </div>

      <div className="flex flex-wrap justify-end gap-3">
        <Button type="submit" loading={pending}>
          Hide review
        </Button>
      </div>
    </form>
  );
}

export function HideReviewDialog({
  reviewId,
  guestName,
  hidden = false,
}: {
  reviewId: string;
  guestName: string;
  hidden?: boolean;
}) {
  const router = useRouter();
  const [attempt, setAttempt] = useState(0);

  const onOpenChange = useCallback(
    (open: boolean) => {
      // Each open starts a fresh form; every close re-reads the list (the row and tile change).
      if (open) setAttempt((count) => count + 1);
      else router.refresh();
    },
    [router],
  );

  return (
    <Dialog onOpenChange={onOpenChange}>
      <DialogTrigger
        className={buttonClass({ variant: "ghost", size: "sm", className: hidden ? "hidden" : "" })}
        aria-label={`Hide the review by ${guestName}`}
      >
        Hide
      </DialogTrigger>
      <DialogContent className="max-h-[calc(100dvh-2rem)] max-w-xl overflow-y-auto">
        <DialogTitle>Hide review</DialogTitle>
        <DialogDescription>
          The review stays in this list. The website stops showing it, and it no longer counts
          towards the property&apos;s rating.
        </DialogDescription>
        <HideReviewForm key={attempt} reviewId={reviewId} />
      </DialogContent>
    </Dialog>
  );
}
