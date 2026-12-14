"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { useRouter } from "next/navigation";
import {
  startTransition,
  useActionState,
  useCallback,
  useEffect,
  useId,
  useState,
  useTransition,
} from "react";
import { useForm } from "react-hook-form";

import type { ActionResult } from "@/lib/action-result";
import {
  Button,
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
  Field,
  FieldError,
  FieldLabel,
  Input,
  useToast,
} from "@superhost/ui";

import { quoteExperienceAction } from "../actions";
import {
  PAYMENT_STARTED_MESSAGE,
  quoteFormSchema,
  type QuoteFormValues,
  toQuotePayload,
} from "../quote";

type QuoteResult = ActionResult<{ id: string }>;

export function QuoteControls({
  reservationId,
  addonId,
  title,
  currency,
  disabled,
  onPaymentStarted,
}: {
  reservationId: string;
  addonId: string;
  title: string;
  currency: string;
  disabled: boolean;
  onPaymentStarted: () => void;
}) {
  const router = useRouter();
  const toast = useToast();
  const ids = useId();
  const [declineOpen, setDeclineOpen] = useState(false);
  const [declinePending, startDecline] = useTransition();
  const [declineError, setDeclineError] = useState<string | null>(null);
  const openDecline = useCallback(() => setDeclineOpen(true), []);
  const closeDecline = useCallback(() => setDeclineOpen(false), []);

  const {
    register,
    handleSubmit,
    reset,
    setError,
    formState: { errors },
  } = useForm<QuoteFormValues>({
    resolver: zodResolver(quoteFormSchema),
    defaultValues: { price: "" },
    mode: "onTouched",
  });

  const boundAction = quoteExperienceAction.bind(null, reservationId, addonId);
  const [state, formAction, pending] = useActionState<QuoteResult | null, FormData>(
    async (previous, formData) => {
      const result = await boundAction(previous, formData);
      if (result.ok) {
        toast.success("Price sent", `${title} is priced for this guest.`);
        reset();
        router.refresh();
      } else if (result.error === PAYMENT_STARTED_MESSAGE) {
        onPaymentStarted();
      }
      return result;
    },
    null,
  );

  // The API names the amount `priceMinor`; the form's field is the decimal `price`.
  useEffect(() => {
    if (state && !state.ok && state.fields?.priceMinor) {
      setError("price", { message: state.fields.priceMinor });
    }
  }, [setError, state]);

  function submit(values: QuoteFormValues) {
    const payload = toQuotePayload(values);
    if (!payload) {
      setError("price", { message: "Enter a price greater than zero." });
      return;
    }
    const data = new FormData();
    data.set("payload", JSON.stringify(payload));
    startTransition(() => formAction(data));
  }

  const decline = useCallback(() => {
    setDeclineError(null);
    const data = new FormData();
    data.set("payload", JSON.stringify({ decline: true }));
    startDecline(async () => {
      const result = await boundAction(null, data);
      if (result.ok) {
        setDeclineOpen(false);
        toast.success("Experience declined", `${title} is not charged to this guest.`);
        router.refresh();
        return;
      }
      if (result.error === PAYMENT_STARTED_MESSAGE) onPaymentStarted();
      setDeclineError(result.error);
    });
  }, [boundAction, onPaymentStarted, router, title, toast]);

  const serverError = state && !state.ok ? state.error : null;

  return (
    <div className="mt-1 flex flex-col gap-2">
      <form noValidate onSubmit={handleSubmit(submit)} className="flex flex-col gap-2">
        <div className="flex flex-wrap items-end gap-3">
          <Field invalid={Boolean(errors.price)} className="min-w-40 flex-1">
            <FieldLabel htmlFor={`${ids}-price`}>Quote price ({currency})</FieldLabel>
            <Input
              id={`${ids}-price`}
              inputMode="decimal"
              placeholder="450.00"
              disabled={disabled}
              {...register("price")}
            />
            {errors.price ? <FieldError match>{errors.price.message}</FieldError> : null}
          </Field>
          <div className="flex flex-wrap gap-2">
            <Button type="submit" size="sm" loading={pending} disabled={disabled}>
              Quote
            </Button>
            <Button variant="ghost" size="sm" disabled={disabled} onClick={openDecline}>
              Decline
            </Button>
          </div>
        </div>
        <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
          {serverError}
        </div>
      </form>

      <Dialog open={declineOpen} onOpenChange={setDeclineOpen}>
        <DialogContent>
          <DialogTitle>Decline {title}?</DialogTitle>
          <DialogDescription>
            The guest is not charged for this experience, and its price stays unset. This cannot be
            undone.
          </DialogDescription>
          <div aria-live="polite" className="mt-4 min-h-5 font-sans text-body-sm text-danger">
            {declineError}
          </div>
          <div className="mt-2 flex flex-wrap justify-end gap-3">
            <Button variant="ghost" size="sm" onClick={closeDecline}>
              Keep price
            </Button>
            <Button variant="danger" size="sm" loading={declinePending} onClick={decline}>
              Decline experience
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </div>
  );
}
