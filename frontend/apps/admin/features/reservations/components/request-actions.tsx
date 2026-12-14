"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import { useRouter } from "next/navigation";
import { useCallback, useState, useTransition } from "react";
import { useForm } from "react-hook-form";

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
  Textarea,
  useToast,
} from "@superhost/ui";
import {
  declineBookingInput,
  type DeclineBookingValues,
  type Reservation,
} from "@superhost/validation";

import { confirmReservationAction, declineReservationAction } from "../actions";

const REASON_HINT = "The guest receives this by email and SMS. Their dates are freed.";

export function RequestActions({ reservation }: { reservation: Reservation }) {
  const router = useRouter();
  const toast = useToast();
  const [confirming, startConfirm] = useTransition();
  const [declineOpen, setDeclineOpen] = useState(false);
  const [declineError, setDeclineError] = useState<string | null>(null);

  const confirm = useCallback(() => {
    startConfirm(async () => {
      const result = await confirmReservationAction(reservation.id);
      if (result.ok) {
        toast.success("Request confirmed", `${reservation.guestName} gets the confirmation now.`);
      } else {
        toast.error("Could not confirm the request", result.error);
      }
      router.refresh();
    });
  }, [reservation.guestName, reservation.id, router, toast]);

  const {
    register,
    handleSubmit,
    reset,
    setError,
    formState: { errors },
  } = useForm<DeclineBookingValues>({
    resolver: zodResolver(declineBookingInput),
    defaultValues: { reason: "" },
    mode: "onTouched",
  });
  const [pending, startDecline] = useTransition();

  const decline = handleSubmit((values) => {
    setDeclineError(null);
    const payload = new FormData();
    payload.set("payload", JSON.stringify(values));
    startDecline(async () => {
      const result = await declineReservationAction(reservation.id, null, payload);
      if (result.ok) {
        setDeclineOpen(false);
        reset({ reason: "" });
        toast.success("Request declined", `${reservation.guestName} gets the reason you wrote.`);
        router.refresh();
        return;
      }
      if (result.fields?.reason) setError("reason", { message: result.fields.reason });
      setDeclineError(result.error);
    });
  });

  return (
    <div className="flex flex-wrap items-center gap-3">
      <Button size="sm" loading={confirming} onClick={confirm}>
        Confirm request
      </Button>
      <Dialog open={declineOpen} onOpenChange={setDeclineOpen}>
        <DialogTrigger className={buttonClass({ variant: "danger", size: "sm" })}>
          Decline
        </DialogTrigger>
        <DialogContent>
          <DialogTitle>Decline {reservation.guestName}&apos;s request?</DialogTitle>
          <DialogDescription>
            The dates are freed for other bookings. The guest keeps the reason you write.
          </DialogDescription>
          <form noValidate onSubmit={decline} className="mt-6 flex flex-col gap-5">
            <Field invalid={Boolean(errors.reason)}>
              <FieldLabel htmlFor="decline-reason">Reason</FieldLabel>
              <Textarea
                {...register("reason")}
                id="decline-reason"
                maxLength={500}
                placeholder="Those dates are already taken."
                aria-describedby="decline-reason-hint"
              />
              <FieldDescription id="decline-reason-hint">{REASON_HINT}</FieldDescription>
              <FieldError match={Boolean(errors.reason)}>{errors.reason?.message}</FieldError>
            </Field>
            <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
              {declineError}
            </div>
            <div className="flex flex-wrap justify-end gap-3">
              <DialogClose className={buttonClass({ variant: "ghost", size: "sm" })}>
                Keep request
              </DialogClose>
              <Button type="submit" variant="danger" size="sm" loading={pending}>
                Decline request
              </Button>
            </div>
          </form>
        </DialogContent>
      </Dialog>
    </div>
  );
}
