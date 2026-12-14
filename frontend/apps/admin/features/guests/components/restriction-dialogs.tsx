"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { startTransition, useActionState, useCallback, useEffect, useId } from "react";
import { type Control, useController, useForm } from "react-hook-form";

import type { ActionResult } from "@/lib/action-result";
import { addDays, formatDate } from "@/lib/dates";
import {
  Button,
  buttonClass,
  type ButtonVariant,
  DatePicker,
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  Field,
  FieldError,
  FieldLabel,
  MonoLabel,
  StatusPill,
  Textarea,
} from "@superhost/ui";
import { type GuestRestrictionInput, guestRestrictionInputFor } from "@superhost/validation";

import { restrictGuestAction } from "../actions";
import type { RestrictionCreated } from "../types";
import { LiftRestrictionDialog } from "./lift-restriction-dialog";

/*
 * The three restriction dialogs of design-tokens.md §8.8. A suspension picks the exclusive end
 * (tomorrow at the earliest, 730 days at the latest) and a ban carries no date; after either, the
 * dialog lists the upcoming bookings staff should review, linked to each stay. Every submit is a
 * server action returning `{ ok, data | error }`.
 */

const DIALOG = "max-h-[calc(100dvh-2rem)] max-w-xl overflow-y-auto";

function AffectedBookingRow({
  booking,
}: {
  booking: RestrictionCreated["affectedBookings"][number];
}) {
  return (
    <li className="flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-mortar py-2 last:border-b-0">
      <Link
        href={`/reservations/${booking.id}`}
        className="inline-flex min-h-11 items-center font-sans text-body-sm font-medium text-ink underline-offset-4 hover:underline"
      >
        {booking.bookingRef ?? "Open booking"}
      </Link>
      <span className="font-mono text-caption uppercase text-slate">
        {formatDate(booking.checkIn)}
      </span>
      <StatusPill domain="reservation.status" status={booking.status} />
    </li>
  );
}

function RestrictionResult({
  created,
  kind,
}: {
  created: RestrictionCreated;
  kind: GuestRestrictionInput["kind"];
}) {
  const until = created.restriction.untilOn;
  const sentence =
    kind === "suspended" && until
      ? `Suspended until ${formatDate(until)}. The guest cannot send new booking requests until this date. Existing bookings are not cancelled.`
      : "Banned. The guest cannot send new booking requests or pay for existing bookings. Existing bookings are not cancelled.";

  return (
    <div className="mt-6 flex flex-col gap-5">
      <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-ink">{sentence}</p>
      <div className="flex flex-col gap-2">
        <MonoLabel>Upcoming bookings</MonoLabel>
        {created.affectedBookings.length === 0 ? (
          <p className="m-0 font-sans text-body-sm text-slate">No upcoming bookings.</p>
        ) : (
          <ul className="m-0 list-none p-0">
            {created.affectedBookings.map((booking) => (
              <AffectedBookingRow key={booking.id} booking={booking} />
            ))}
          </ul>
        )}
      </div>
      <div className="flex justify-end">
        <DialogClose className={buttonClass({ size: "sm" })}>Done</DialogClose>
      </div>
    </div>
  );
}

function SuspendedUntilField({
  control,
  today,
}: {
  control: Control<GuestRestrictionInput>;
  today: string;
}) {
  const id = useId();
  const { field, fieldState } = useController({ control, name: "untilOn" });
  return (
    <Field invalid={Boolean(fieldState.error)}>
      <FieldLabel htmlFor={id}>Suspended until</FieldLabel>
      <DatePicker
        id={id}
        label="Suspended until"
        name="untilOn"
        value={field.value ?? null}
        onChange={field.onChange}
        min={addDays(today, 1)}
        max={addDays(today, 730)}
      />
      <p className="m-0 font-sans text-body-sm text-slate">
        The first day the guest may send a new booking request.
      </p>
      {fieldState.error ? <FieldError match>{fieldState.error.message}</FieldError> : null}
    </Field>
  );
}

function RestrictionForm({
  guestKey,
  kind,
  today,
}: {
  guestKey: string;
  kind: GuestRestrictionInput["kind"];
  today: string;
}) {
  const {
    register,
    control,
    handleSubmit,
    setError,
    formState: { errors },
  } = useForm<GuestRestrictionInput>({
    resolver: zodResolver(guestRestrictionInputFor(today)),
    defaultValues: { kind, reason: "", untilOn: undefined },
    mode: "onTouched",
  });
  const [state, formAction, pending] = useActionState<
    ActionResult<RestrictionCreated> | null,
    FormData
  >(async (previous, formData) => restrictGuestAction(guestKey, previous, formData), null);

  // A server field rule lands on its field; anything else stays in the form bar.
  useEffect(() => {
    if (!state || state.ok || !state.fields) return;
    if (state.fields.reason) setError("reason", { message: state.fields.reason });
    if (state.fields.untilOn) setError("untilOn", { message: state.fields.untilOn });
  }, [setError, state]);

  if (state?.ok) return <RestrictionResult created={state.data} kind={kind} />;

  function submit(values: GuestRestrictionInput) {
    const payload = new FormData();
    payload.set("payload", JSON.stringify(values));
    startTransition(() => formAction(payload));
  }

  const serverError = state && !state.ok ? state.error : null;

  return (
    <form noValidate onSubmit={handleSubmit(submit)} className="mt-6 flex flex-col gap-5">
      {kind === "suspended" ? <SuspendedUntilField control={control} today={today} /> : null}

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
        <Button type="submit" variant={kind === "banned" ? "danger" : "primary"} loading={pending}>
          {kind === "suspended" ? "Suspend guest" : "Ban guest"}
        </Button>
      </div>
    </form>
  );
}

function RestrictionDialog({
  guestKey,
  kind,
  today,
  trigger,
  variant,
  hidden = false,
}: {
  guestKey: string;
  kind: GuestRestrictionInput["kind"];
  today: string;
  trigger: string;
  variant: ButtonVariant;
  hidden?: boolean;
}) {
  const router = useRouter();
  const onOpenChange = useCallback(
    (open: boolean) => {
      // On close, the page re-reads the guest: the header actions and the history change.
      if (!open) router.refresh();
    },
    [router],
  );
  const suspended = kind === "suspended";
  return (
    <Dialog onOpenChange={onOpenChange}>
      <DialogTrigger
        className={buttonClass({ variant, size: "sm", className: hidden ? "hidden" : undefined })}
      >
        {trigger}
      </DialogTrigger>
      <DialogContent className={DIALOG}>
        <DialogTitle>{suspended ? "Suspend guest" : "Ban guest"}</DialogTitle>
        <DialogDescription>
          {suspended
            ? "The guest cannot send new booking requests until this date. Existing bookings are not cancelled. The guest is not told the reason."
            : "The guest cannot send new booking requests or pay for existing bookings. Existing bookings are not cancelled; review them below."}
        </DialogDescription>
        <RestrictionForm guestKey={guestKey} kind={kind} today={today} />
      </DialogContent>
    </Dialog>
  );
}

export function SuspendGuestDialog({
  guestKey,
  today,
  hidden,
}: {
  guestKey: string;
  today: string;
  hidden?: boolean;
}) {
  return (
    <RestrictionDialog
      guestKey={guestKey}
      kind="suspended"
      today={today}
      trigger="Suspend"
      variant="ghost"
      hidden={hidden}
    />
  );
}

export function BanGuestDialog({
  guestKey,
  today,
  hidden,
}: {
  guestKey: string;
  today: string;
  hidden?: boolean;
}) {
  return (
    <RestrictionDialog
      guestKey={guestKey}
      kind="banned"
      today={today}
      trigger="Ban"
      variant="danger"
      hidden={hidden}
    />
  );
}

export function GuestActions({
  guestKey,
  today,
  activeRestrictionId,
}: {
  guestKey: string;
  today: string;
  activeRestrictionId: string | null;
}) {
  const active = activeRestrictionId !== null;
  return (
    <div className="flex flex-wrap items-center gap-3">
      <SuspendGuestDialog guestKey={guestKey} today={today} hidden={active} />
      <BanGuestDialog guestKey={guestKey} today={today} hidden={active} />
      <LiftRestrictionDialog
        guestKey={guestKey}
        restrictionId={activeRestrictionId ?? ""}
        hidden={!active}
      />
    </div>
  );
}
