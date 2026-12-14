"use client";

import { zodResolver } from "@hookform/resolvers/zod";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  type FormEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useState,
  useTransition,
} from "react";
import { useForm } from "react-hook-form";

import {
  cancelReservationAction,
  checkInAction,
  checkOutAction,
  confirmReservationAction,
  createReservationAction,
  declineReservationAction,
  HoldCountdown,
  RestrictionNotice,
} from "@/features/reservations";
import type { ActionResult } from "@/lib/action-result";
import { formatDate, nightsBetween } from "@/lib/dates";
import { formatMoney } from "@/lib/money";
import {
  Button,
  buttonClass,
  ButtonLink,
  DateRangePicker,
  type DateRangeValue,
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  MonoLabel,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Sheet,
  SheetContent,
  SheetDescription,
  SheetTitle,
  StatusPill,
  toastManager,
} from "@superhost/ui";
import {
  declineBookingInput,
  type DeclineBookingValues,
  type Reservation,
} from "@superhost/validation";

import { createBlockAction, deleteBlockAction, getReservationAction } from "../actions";
import type { CalendarBar } from "../layout";

/* The 480 px right sheet (design-tokens.md §7.2): a clicked bar or a selected range. Status-specific
 * actions; website requests are answered here with the booking server actions. */

const SHEET_WIDTH = "w-[min(30rem,calc(100vw-1.5rem))]";
const SHEET_CLASS = `z-50 flex flex-col gap-6 p-6 ${SHEET_WIDTH}`;
const PICKER_LABELS = { from: "Check-in", to: "Check-out" };

function listingsOf(listings: ListingOption[], propertyId: string | undefined) {
  return listings.filter((listing) => listing.propertyId === propertyId);
}

export interface ListingOption {
  id: string;
  propertyId: string;
  title: string;
  channel: string;
}

export type SheetSelection =
  | { kind: "range"; propertyId: string | null; from: string; to: string }
  | { kind: "entry"; propertyId: string; bar: CalendarBar };

export function CalendarSheet({
  selection,
  onOpenChange,
  properties,
  listings,
  canManage,
}: {
  selection: SheetSelection | null;
  onOpenChange: (open: boolean) => void;
  properties: { id: string; name: string }[];
  listings: ListingOption[];
  canManage: boolean;
}) {
  const close = useCallback(() => onOpenChange(false), [onOpenChange]);
  const propertyName =
    properties.find((property) => property.id === selection?.propertyId)?.name ?? null;

  return (
    <Sheet open={selection !== null} onOpenChange={onOpenChange}>
      <SheetContent side="right" className={SHEET_CLASS}>
        {selection?.kind === "range" ? (
          <RangeContent
            key={`${selection.propertyId ?? "all"}-${selection.from}-${selection.to}`}
            from={selection.from}
            to={selection.to}
            initialPropertyId={selection.propertyId}
            properties={properties}
            allListings={listings}
            onDone={close}
          />
        ) : selection?.kind === "entry" ? (
          <EntryContent
            key={selection.bar.key}
            bar={selection.bar}
            propertyName={propertyName ?? "Property"}
            canManage={canManage}
            onDone={close}
          />
        ) : null}
      </SheetContent>
    </Sheet>
  );
}

/* ---- a selected range: new reservation or block ---- */

function RangeContent({
  from,
  to,
  initialPropertyId,
  properties,
  allListings,
  onDone,
}: {
  from: string;
  to: string;
  initialPropertyId: string | null;
  properties: { id: string; name: string }[];
  allListings: ListingOption[];
  onDone: () => void;
}) {
  const [propertyId, setPropertyId] = useState<string | null>(initialPropertyId);
  const [range, setRange] = useState<DateRangeValue | null>({ from, to });
  const nights = range ? nightsBetween(range.from, range.to) : nightsBetween(from, to);
  const chosenProperty = properties.find((property) => property.id === propertyId) ?? null;
  const propertyListings = listingsOf(allListings, propertyId ?? undefined);

  return (
    <>
      <div className="flex flex-col gap-2 pr-12">
        <MonoLabel>New reservation or block</MonoLabel>
        <SheetTitle className="m-0 break-words font-sans text-subheading-lg font-book uppercase text-ink">
          {chosenProperty?.name ?? "Choose a property"}
        </SheetTitle>
        <SheetDescription className="m-0 font-sans text-body-sm text-slate">
          {nights} {nights === 1 ? "night" : "nights"}. Check-out is the day the guest leaves, so
          that night stays free.
        </SheetDescription>
      </div>

      {initialPropertyId === null ? (
        <Field>
          <FieldLabel>Property</FieldLabel>
          <Select
            name="propertyId"
            items={propertyItems(properties)}
            value={propertyId}
            onValueChange={setPropertyId}
          >
            <SelectTrigger>
              <SelectValue placeholder="Choose a property" />
            </SelectTrigger>
            <SelectContent>
              {properties.map((property) => (
                <SelectItem key={property.id} value={property.id}>
                  {property.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
      ) : null}

      <DateRangePicker
        label="Dates"
        labels={PICKER_LABELS}
        value={range}
        onChange={setRange}
        minNights={1}
        maxNights={93}
      />

      {propertyId === null ? (
        <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
          Choose a home first, then its listings appear here.
        </p>
      ) : range === null ? null : propertyListings.length === 0 ? (
        <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
          This property has no listing yet. Add one before booking or blocking dates.{" "}
          <Link href="/listings" className="font-medium text-ink underline underline-offset-4">
            Go to listings
          </Link>
        </p>
      ) : (
        <div className="flex flex-col gap-8" key={propertyId}>
          <section className="flex flex-col gap-4">
            <MonoLabel className="text-ink">Add a reservation</MonoLabel>
            <ReservationForm
              from={range.from}
              to={range.to}
              listings={propertyListings}
              onDone={onDone}
            />
          </section>
          <section className="flex flex-col gap-4">
            <MonoLabel className="text-ink">Block the dates instead</MonoLabel>
            <BlockForm
              from={range.from}
              to={range.to}
              listings={propertyListings}
              onDone={onDone}
            />
          </section>
        </div>
      )}
    </>
  );
}

function ReservationForm({
  from,
  to,
  listings,
  onDone,
}: {
  from: string;
  to: string;
  listings: ListingOption[];
  onDone: () => void;
}) {
  const router = useRouter();
  const [localError, setLocalError] = useState<string | null>(null);
  const [pending, startSubmit] = useTransition();
  const [result, setResult] = useState<ActionResult<{ id: string }> | null>(null);

  const submit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const form = new FormData(event.currentTarget);
      const guestName = String(form.get("guestName") ?? "").trim();
      const guestCount = Number(form.get("guestCount") ?? 0);
      if (!guestName) {
        setLocalError("Enter the guest's name.");
        return;
      }
      if (!Number.isInteger(guestCount) || guestCount < 1 || guestCount > 50) {
        setLocalError("Enter between 1 and 50 guests.");
        return;
      }
      setLocalError(null);
      const payload = new FormData();
      payload.set(
        "payload",
        JSON.stringify({
          listingId: String(form.get("listingId")),
          guestName,
          guestCount,
          checkIn: from,
          checkOut: to,
          status: "confirmed",
          notes: String(form.get("notes") ?? ""),
        }),
      );
      startSubmit(async () => {
        const next = await createReservationAction(null, payload);
        setResult(next);
        if (next.ok) {
          toastManager.add({ title: "Stay added", type: "success" });
          onDone();
          router.refresh();
        }
      });
    },
    [from, onDone, router, to],
  );

  return (
    <form noValidate onSubmit={submit} className="flex flex-col gap-4">
      <ListingSelect listings={listings} />
      <Field>
        <FieldLabel>Guest name</FieldLabel>
        <Input name="guestName" autoComplete="off" maxLength={120} />
      </Field>
      <Field>
        <FieldLabel>Guests</FieldLabel>
        <Input
          name="guestCount"
          type="number"
          inputMode="numeric"
          min={1}
          max={50}
          defaultValue={2}
        />
      </Field>
      <Field>
        <FieldLabel>Notes</FieldLabel>
        <textarea name="notes" maxLength={4000} rows={2} className={TEXTAREA} />
      </Field>
      <ErrorLine message={localError ?? (result && !result.ok ? result.error : null)} />
      <ConflictList result={result} />
      <Button type="submit" loading={pending}>
        Add stay
      </Button>
    </form>
  );
}

function BlockForm({
  from,
  to,
  listings,
  onDone,
}: {
  from: string;
  to: string;
  listings: ListingOption[];
  onDone: () => void;
}) {
  const router = useRouter();
  const [pending, startSubmit] = useTransition();
  const [result, setResult] = useState<ActionResult<{ id: string }> | null>(null);

  const submit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const form = new FormData(event.currentTarget);
      const payload = new FormData();
      payload.set(
        "payload",
        JSON.stringify({
          listingId: String(form.get("listingId")),
          startsOn: from,
          endsOn: to,
          reason: String(form.get("reason") ?? "").trim() || undefined,
        }),
      );
      startSubmit(async () => {
        const next = await createBlockAction(null, payload);
        setResult(next);
        if (next.ok) {
          toastManager.add({ title: "Dates blocked", type: "success" });
          onDone();
          router.refresh();
        }
      });
    },
    [from, onDone, router, to],
  );

  return (
    <form noValidate onSubmit={submit} className="flex flex-col gap-4">
      <ListingSelect listings={listings} />
      <Field>
        <FieldLabel>Reason</FieldLabel>
        <Input name="reason" defaultValue="Owner stay" maxLength={200} />
      </Field>
      <ErrorLine message={result && !result.ok ? result.error : null} />
      <ConflictList result={result} />
      <Button type="submit" variant="ghost" loading={pending}>
        Block these dates
      </Button>
    </form>
  );
}

/* ---- a clicked bar ---- */

function EntryContent({
  bar,
  propertyName,
  onDone,
  canManage,
}: {
  bar: CalendarBar;
  propertyName: string;
  onDone: () => void;
  canManage: boolean;
}) {
  return (
    <>
      <div className="flex flex-col gap-2 pr-12">
        <MonoLabel>{kindLabel(bar)}</MonoLabel>
        <SheetTitle className="m-0 break-words font-sans text-subheading-lg font-book uppercase text-ink">
          {bar.label}
        </SheetTitle>
        <SheetDescription className="m-0 font-sans text-body-sm text-slate">
          {propertyName} · {formatDate(bar.start)} to {formatDate(bar.end)}
        </SheetDescription>
        <div className="flex flex-wrap items-center gap-2">
          {bar.status ? <StatusPill domain="reservation.status" status={bar.status} /> : null}
          {bar.source !== "manual" ? (
            <StatusPill domain="calendar.source" status={bar.source} />
          ) : null}
          {bar.bookingRef ? (
            <span className="font-mono text-caption uppercase text-slate">{bar.bookingRef}</span>
          ) : null}
        </div>
      </div>

      {bar.type === "block" ? (
        <BlockDetail bar={bar} onDone={onDone} canManage={canManage} />
      ) : (
        <ReservationDetail bar={bar} onDone={onDone} canManage={canManage} />
      )}
    </>
  );
}

function ReservationDetail({
  bar,
  onDone,
  canManage,
}: {
  bar: CalendarBar;
  onDone: () => void;
  canManage: boolean;
}) {
  const router = useRouter();
  const [reservation, setReservation] = useState<Reservation | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    void getReservationAction(bar.id).then((result) => {
      if (!active) return;
      if (result.ok) setReservation(result.data);
      else setError(result.error);
    });
    return () => {
      active = false;
    };
  }, [bar.id]);

  const refresh = useCallback(() => {
    onDone();
    router.refresh();
  }, [onDone, router]);

  return (
    <>
      {error ? <ErrorLine message={error} /> : null}
      {reservation ? (
        <>
          <RestrictionNotice kind={reservation.guestRestriction} />
          <dl className="m-0 grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-2 font-sans text-body-sm">
            <Detail label="Dates">
              {formatDate(reservation.checkIn)} to {formatDate(reservation.checkOut)} ·{" "}
              {reservation.nights} {reservation.nights === 1 ? "night" : "nights"}
            </Detail>
            <Detail label="Guests">{reservation.guestCount}</Detail>
            <Detail label="Guest">{reservation.guestName}</Detail>
            <Detail label="Contact">
              {reservation.guestEmail ?? "No email"} · {reservation.guestPhone ?? "No phone"}
            </Detail>
            <Detail label="Total">
              {reservation.totalMinor !== null && reservation.currency
                ? formatMoney(reservation.totalMinor, reservation.currency)
                : "Not priced"}
            </Detail>
            {reservation.holdExpiresAt ? (
              <Detail label="Hold">
                <HoldCountdown holdExpiresAt={reservation.holdExpiresAt} className="text-ink" />
              </Detail>
            ) : null}
            {reservation.cancelReason ? (
              <Detail label="Reason">{reservation.cancelReason}</Detail>
            ) : null}
          </dl>
        </>
      ) : error ? null : (
        <p className="m-0 font-sans text-body-sm text-slate">Loading the stay…</p>
      )}

      <div className="flex flex-col gap-3">
        <Actions reservation={reservation} bar={bar} onDone={refresh} canManage={canManage} />
        <ButtonLink as={Link} href={`/reservations/${bar.id}`} variant="ghost" onClick={onDone}>
          Open reservation
        </ButtonLink>
      </div>
    </>
  );
}

function BlockDetail({
  bar,
  onDone,
  canManage,
}: {
  bar: CalendarBar;
  onDone: () => void;
  canManage: boolean;
}) {
  const router = useRouter();
  const [confirming, setConfirming] = useState(false);
  const [pending, startDelete] = useTransition();

  const remove = useCallback(() => {
    startDelete(async () => {
      const result = await deleteBlockAction(bar.id);
      if (result.ok) {
        toastManager.add({ title: "Block removed", type: "success" });
        onDone();
        router.refresh();
      } else {
        toastManager.add({
          title: "Could not remove block",
          description: result.error,
          type: "error",
        });
      }
    });
  }, [bar.id, onDone, router]);
  const ask = useCallback(() => setConfirming(true), []);
  const keep = useCallback(() => setConfirming(false), []);

  if (bar.source === "ical") {
    return (
      <p className="m-0 font-sans text-body-sm text-slate">
        This block comes from an iCal feed. Change it in the source calendar.
      </p>
    );
  }
  if (!canManage) {
    return (
      <p className="m-0 font-sans text-body-sm text-slate">
        Only owners, admins and managers can remove a block.
      </p>
    );
  }
  return (
    <div className="flex flex-col gap-3">
      <p className="m-0 font-sans text-body-sm text-slate">
        {bar.nights} {bar.nights === 1 ? "night" : "nights"} blocked: {bar.label}
      </p>
      {confirming ? (
        <p className="m-0 font-sans text-body-sm text-danger">
          Remove these dates from the calendar?
        </p>
      ) : null}
      <div className="flex flex-wrap gap-3">
        <Button variant="danger" loading={pending} onClick={confirming ? remove : ask}>
          {confirming ? "Yes, remove block" : "Remove block"}
        </Button>
        {confirming ? (
          <Button variant="ghost" onClick={keep}>
            Keep block
          </Button>
        ) : null}
      </div>
    </div>
  );
}

function Actions({
  reservation,
  bar,
  onDone,
  canManage,
}: {
  reservation: Reservation | null;
  bar: CalendarBar;
  onDone: () => void;
  canManage: boolean;
}) {
  const [pending, startAction] = useTransition();
  const [declineOpen, setDeclineOpen] = useState(false);
  const [move, setMove] = useState<"in" | "out" | null>(null);
  const isRequest = reservation?.source === "website" && reservation.status === "tentative";
  const paymentBlocked = reservation?.source === "website" && reservation.paymentStatus !== "paid";
  const canCheckIn =
    (reservation?.status === "tentative" || reservation?.status === "confirmed") && !paymentBlocked;
  const canCheckOut = reservation?.status === "confirmed" || reservation?.status === "checked_in";
  const canCancel =
    canManage && (reservation?.status === "tentative" || reservation?.status === "confirmed");
  const managed = bar.source === "ical";

  const run = useCallback(
    (call: () => Promise<ActionResult<unknown>>, title: string) => {
      startAction(async () => {
        const result = await call();
        if (result.ok) {
          toastManager.add({ title, type: "success" });
          onDone();
        } else {
          toastManager.add({
            title: "That did not work",
            description: result.error,
            type: "error",
          });
        }
      });
    },
    [onDone],
  );

  const confirm = useCallback(
    () => run(() => confirmReservationAction(bar.id), "Request confirmed"),
    [bar.id, run],
  );
  const checkIn = useCallback(() => run(() => checkInAction(bar.id), "Checked in"), [bar.id, run]);
  const checkOut = useCallback(
    () => run(() => checkOutAction(bar.id), "Checked out"),
    [bar.id, run],
  );
  const cancel = useCallback(
    () => run(() => cancelReservationAction(bar.id), "Stay cancelled"),
    [bar.id, run],
  );
  const askCheckIn = useCallback(() => setMove("in"), []);
  const askCheckOut = useCallback(() => setMove("out"), []);
  const onMoveOpenChange = useCallback((open: boolean) => {
    if (!open) setMove(null);
  }, []);
  const openDecline = useCallback(() => setDeclineOpen(true), []);
  const closeDecline = useCallback(() => setDeclineOpen(false), []);

  if (managed) {
    return (
      <p className="m-0 font-sans text-body-sm text-slate">
        This stay comes from an iCal feed. Change it in the source calendar.
      </p>
    );
  }
  if (isRequest) {
    return (
      <div className="flex flex-col gap-3">
        <div className="flex flex-wrap gap-3">
          <Button loading={pending} onClick={confirm}>
            Confirm request
          </Button>
          <Button variant="danger" onClick={declineOpen ? closeDecline : openDecline}>
            {declineOpen ? "Keep request" : "Decline"}
          </Button>
        </div>
        {declineOpen ? (
          <DeclineForm
            reservationId={bar.id}
            guestName={reservation?.guestName ?? bar.label}
            onDeclined={onDone}
          />
        ) : null}
      </div>
    );
  }
  return (
    <div className="flex flex-wrap gap-3">
      {canCheckIn ? (
        <Button loading={pending} onClick={askCheckIn}>
          Check in
        </Button>
      ) : null}
      {canCheckOut ? (
        <Button variant="ghost" loading={pending} onClick={askCheckOut}>
          Check out
        </Button>
      ) : null}
      {paymentBlocked ? (
        <p className="m-0 font-sans text-body-sm text-slate">
          Check-in opens when the guest has paid.
        </p>
      ) : null}
      {canCancel ? (
        <Button variant="danger" loading={pending} onClick={cancel}>
          Cancel stay
        </Button>
      ) : null}
      <Dialog open={move !== null} onOpenChange={onMoveOpenChange}>
        <DialogContent>
          <DialogTitle>
            {move === "out"
              ? `Check out ${reservation?.guestName ?? bar.label}?`
              : `Check in ${reservation?.guestName ?? bar.label}?`}
          </DialogTitle>
          <DialogDescription>
            {move === "out"
              ? "This closes the stay and creates the turnover cleaning. A checked-out stay cannot be reopened."
              : "This marks the guest as staying. Check the dates before confirming."}
          </DialogDescription>
          <div className="mt-6 flex flex-wrap justify-end gap-3">
            <DialogClose className={buttonClass({ variant: "ghost", size: "sm" })}>
              Keep as is
            </DialogClose>
            <Button
              variant={move === "out" ? "danger" : "primary"}
              size="sm"
              loading={pending}
              onClick={move === "out" ? checkOut : checkIn}
            >
              {move === "out" ? "Check out" : "Check in"}
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </div>
  );
}

function DeclineForm({
  reservationId,
  guestName,
  onDeclined,
}: {
  reservationId: string;
  guestName: string;
  onDeclined: () => void;
}) {
  const [error, setError] = useState<string | null>(null);
  const [pending, startDecline] = useTransition();
  const {
    register,
    handleSubmit,
    setError: setFieldError,
    formState: { errors },
  } = useForm<DeclineBookingValues>({
    resolver: zodResolver(declineBookingInput),
    defaultValues: { reason: "" },
    mode: "onTouched",
  });

  const decline = handleSubmit((values) => {
    setError(null);
    const payload = new FormData();
    payload.set("payload", JSON.stringify(values));
    startDecline(async () => {
      const result = await declineReservationAction(reservationId, null, payload);
      if (result.ok) {
        toastManager.add({ title: "Request declined", description: guestName, type: "success" });
        onDeclined();
        return;
      }
      if (result.fields?.reason) setFieldError("reason", { message: result.fields.reason });
      setError(result.error);
    });
  });

  return (
    <form noValidate onSubmit={decline} className="flex flex-col gap-3 rounded-card-sm bg-mist p-3">
      <Field invalid={Boolean(errors.reason)}>
        <FieldLabel htmlFor="decline-reason">Reason for declining</FieldLabel>
        <textarea
          {...register("reason")}
          id="decline-reason"
          maxLength={500}
          rows={3}
          className={TEXTAREA}
          placeholder="Those dates are already taken."
          aria-describedby="decline-reason-hint"
        />
        <FieldDescription id="decline-reason-hint">
          The guest receives this by email and SMS. Their dates are freed.
        </FieldDescription>
        <FieldError match={Boolean(errors.reason)}>{errors.reason?.message}</FieldError>
      </Field>
      <ErrorLine message={error} />
      <Button type="submit" variant="danger" loading={pending}>
        Decline request
      </Button>
    </form>
  );
}

function Detail({ label, children }: { label: string; children: ReactNode }) {
  return (
    <>
      <dt className="font-mono text-caption uppercase text-slate">{label}</dt>
      <dd className="m-0 min-w-0 break-words text-ink">{children}</dd>
    </>
  );
}

function kindLabel(bar: CalendarBar): string {
  if (bar.type === "block") return "Block";
  if (bar.status === "tentative" && bar.source === "website") return "Website request";
  if (bar.status === "tentative") return "Tentative stay";
  if (bar.status === "checked_out") return "Checked out";
  return "Stay";
}

function listingItems(listings: ListingOption[]) {
  return listings.map((listing) => ({ value: listing.id, label: listing.title }));
}

function propertyItems(properties: { id: string; name: string }[]) {
  return properties.map((property) => ({ value: property.id, label: property.name }));
}

function ListingSelect({ listings }: { listings: ListingOption[] }) {
  return (
    <Field>
      <FieldLabel>Listing</FieldLabel>
      <Select name="listingId" items={listingItems(listings)} defaultValue={listings[0]?.id}>
        <SelectTrigger>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {listings.map((listing) => (
            <SelectItem key={listing.id} value={listing.id}>
              {listing.title}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Field>
  );
}

function ConflictList({ result }: { result: ActionResult<{ id: string }> | null }) {
  if (!result || result.ok || !result.conflicts || result.conflicts.length === 0) return null;
  return (
    <div role="alert" className="flex flex-col gap-2 rounded-card-sm bg-mist p-4">
      <p className="m-0 font-sans text-body-sm font-medium text-ink">These dates clash with:</p>
      <ul className="m-0 flex list-none flex-col gap-1 p-0">
        {result.conflicts.map((conflict) => (
          <li
            key={`${conflict.type}-${conflict.id}`}
            className="font-mono text-caption uppercase text-slate"
          >
            {conflict.type} · {formatDate(conflict.start)} to {formatDate(conflict.end)}
          </li>
        ))}
      </ul>
    </div>
  );
}

function ErrorLine({ message }: { message: string | null }) {
  return (
    <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
      {message}
    </div>
  );
}

const TEXTAREA =
  "w-full rounded-btn-sm border-[1.5px] border-taupe bg-mist px-3 py-2.5 font-sans text-body text-ink focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay";
