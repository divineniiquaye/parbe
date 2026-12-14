"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { useRouter } from "next/navigation";
import { startTransition, useActionState, useCallback, useEffect, useState } from "react";
import { type Control, useController, useForm } from "react-hook-form";

import type { ActionResult } from "@/lib/action-result";
import {
  Button,
  buttonClass,
  Checkbox,
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
} from "@superhost/ui";
import {
  type ReviewChannel,
  type ReviewContacts,
  type ReviewRequest,
  reviewRequestInput,
  type ReviewRequestValues,
} from "@superhost/validation";

import { requestReviewAction } from "../actions";

/*
 * `Request a review` (design-tokens.md §8.8, api.md §25.1). Both channel checkboxes are shown; the
 * ones with no usable contact are disabled, and only the channels that can reach the guest start
 * checked. The API skips unusable channels and enforces the 24-hour limit. The shared schema checks
 * the body again before the server action calls the API.
 */

const EMAIL_ID = "review-channel-email";
const SMS_ID = "review-channel-sms";

function ChannelCheckbox({
  control,
  channel,
  label,
  id,
  disabled = false,
}: {
  control: Control<ReviewRequestValues>;
  channel: ReviewChannel;
  label: string;
  id: string;
  disabled?: boolean;
}) {
  const { field } = useController({ control, name: "channels" });
  const checked = (field.value ?? []).includes(channel);
  const onCheckedChange = useCallback(
    (next: boolean) => {
      const current = field.value ?? [];
      field.onChange(next ? [...current, channel] : current.filter((value) => value !== channel));
    },
    [channel, field],
  );
  return (
    <div className="flex min-h-11 items-center gap-3">
      <Checkbox
        checked={checked}
        onCheckedChange={onCheckedChange}
        disabled={disabled}
        aria-labelledby={id}
      />
      <span
        id={id}
        className={disabled ? "font-sans text-body text-slate" : "font-sans text-body text-ink"}
      >
        {label}
      </span>
    </div>
  );
}

function RequestReviewForm({
  reservationId,
  channels,
  contacts,
}: {
  reservationId: string;
  channels: ReviewChannel[];
  contacts: ReviewContacts;
}) {
  const router = useRouter();
  const { control, handleSubmit, setError, formState } = useForm<ReviewRequestValues>({
    resolver: zodResolver(reviewRequestInput),
    defaultValues: { channels },
    mode: "onTouched",
  });
  const [state, formAction, pending] = useActionState<ActionResult<ReviewRequest> | null, FormData>(
    async (previous, formData) => {
      const result = await requestReviewAction(reservationId, previous, formData);
      if (result.ok) router.refresh();
      return result;
    },
    null,
  );

  useEffect(() => {
    if (!state || state.ok || !state.fields) return;
    if (state.fields.channels) setError("channels", { message: state.fields.channels });
  }, [setError, state]);

  function submit(values: ReviewRequestValues) {
    const payload = new FormData();
    payload.set("payload", JSON.stringify(values));
    startTransition(() => formAction(payload));
  }

  if (state?.ok) {
    return (
      <div className="mt-6 flex flex-col gap-5">
        <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-ink">
          Review request sent. The link reaches the guest by the channels you chose.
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
      <fieldset className="m-0 flex flex-col gap-1 border-0 p-0">
        <legend className="mb-1 font-sans text-body-sm font-medium text-ink">Channels</legend>
        <ChannelCheckbox
          control={control}
          channel="email"
          label="Email"
          id={EMAIL_ID}
          disabled={!contacts.email}
        />
        <ChannelCheckbox
          control={control}
          channel="sms"
          label="SMS"
          id={SMS_ID}
          disabled={!contacts.sms}
        />
        {formState.errors.channels ? (
          <p className="m-0 font-sans text-body-sm text-danger">
            {formState.errors.channels.message}
          </p>
        ) : null}
      </fieldset>

      <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
        {serverError}
      </div>

      <div className="flex flex-wrap justify-end gap-3">
        <Button type="submit" loading={pending}>
          Send request
        </Button>
      </div>
    </form>
  );
}

export function RequestReviewDialog({
  reservationId,
  channels,
  contacts,
}: {
  reservationId: string;
  channels: ReviewChannel[];
  contacts: ReviewContacts;
}) {
  const [attempt, setAttempt] = useState(0);
  const onOpenChange = useCallback((open: boolean) => {
    // Every open starts with the channels checked again; a closed dialog keeps no half state.
    if (open) setAttempt((count) => count + 1);
  }, []);

  return (
    <Dialog onOpenChange={onOpenChange}>
      <DialogTrigger className={buttonClass({ size: "sm" })}>Request a review</DialogTrigger>
      <DialogContent className="max-h-[calc(100dvh-2rem)] max-w-xl overflow-y-auto">
        <DialogTitle>Request a review</DialogTitle>
        <DialogDescription>
          We send one link by the channels you choose. The guest does not need to sign in.
        </DialogDescription>
        <RequestReviewForm
          key={attempt}
          reservationId={reservationId}
          channels={channels}
          contacts={contacts}
        />
      </DialogContent>
    </Dialog>
  );
}
