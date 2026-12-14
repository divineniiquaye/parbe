"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  type FormEvent,
  startTransition,
  useActionState,
  useCallback,
  useId,
  useState,
} from "react";

import { guestPhoneSave, PHONE_FORMAT_MESSAGE, storedGuestPhone } from "@/features/auth";
import type { ActionResult } from "@/lib/action-result";
import { formatDate } from "@/lib/dates";
import { parseMoneyInput } from "@/lib/money";
import {
  Button,
  ButtonLink,
  cn,
  DateRangePicker,
  type DateRangeValue,
  Field,
  FieldError,
  FieldLabel,
  Input,
  PhoneInput,
  type PhoneInputChange,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  toastManager,
} from "@superhost/ui";
import type { Reservation } from "@superhost/validation";

// The picker's hidden inputs carry the stay as `checkIn` and `checkOut`, which the submit reads.
const STAY_NAMES = { from: "checkIn", to: "checkOut" };
const STAY_HALVES = { from: "Check-in", to: "Check-out" };
const STATUS_ITEMS = [
  { value: "confirmed", label: "Confirmed" },
  { value: "tentative", label: "Tentative" },
];

export interface ReservationListingOption {
  id: string;
  title: string;
  currency: string;
}

type SaveAction = (
  previous: ActionResult<{ id: string }> | null,
  formData: FormData,
) => Promise<ActionResult<{ id: string }>>;

export function ReservationForm({
  mode,
  listings,
  reservation,
  prefill,
  action,
}: {
  mode: "create" | "edit";
  listings?: ReservationListingOption[];
  reservation?: Reservation;
  prefill?: { listingId?: string; checkIn?: string; checkOut?: string };
  action: SaveAction;
}) {
  const router = useRouter();
  const icalLocked = reservation?.source === "ical";
  const websiteLocked = reservation?.source === "website";
  // Checked-out and cancelled stays cannot be patched (api.md §6): show them read-only rather than
  // offering a Save that always fails with invalid_transition.
  const closed = reservation?.status === "cancelled" || reservation?.status === "checked_out";
  const detailsLocked = icalLocked || websiteLocked || closed;
  const [localError, setLocalError] = useState<string | null>(null);
  const [state, formAction, pending] = useActionState<
    ActionResult<{ id: string }> | null,
    FormData
  >(async (previous, formData) => {
    const result = await action(previous, formData);
    if (result.ok) {
      toastManager.add({ title: mode === "create" ? "Stay added" : "Stay saved", type: "success" });
      if (mode === "create") router.push(`/reservations/${result.data.id}`);
    }
    return result;
  }, null);

  const defaults = {
    listingId: reservation?.listingId ?? prefill?.listingId ?? listings?.[0]?.id ?? "",
    guestName: reservation?.guestName ?? "",
    guestEmail: reservation?.guestEmail ?? "",
    guestCount: String(reservation?.guestCount ?? 2),
    checkIn: reservation?.checkIn ?? prefill?.checkIn ?? "",
    checkOut: reservation?.checkOut ?? prefill?.checkOut ?? "",
    status: reservation?.status ?? "confirmed",
    total:
      reservation?.totalMinor !== null && reservation?.totalMinor !== undefined
        ? String(reservation.totalMinor / 100)
        : "",
    currency: reservation?.currency ?? listings?.[0]?.currency ?? "GHS",
    notes: reservation?.notes ?? "",
  };

  // The stay as one range. The picker writes `checkIn` and `checkOut` into the form on every change.
  const [stay, setStay] = useState<DateRangeValue | null>(
    defaults.checkIn && defaults.checkOut
      ? { from: defaults.checkIn, to: defaults.checkOut }
      : null,
  );

  // The stored guest phone is left out of a save unless the user changes the field (guestPhoneSave).
  // A stored number the field cannot parse starts empty, with a note that it is kept.
  const storedPhone = reservation?.guestPhone ?? null;
  const savedPhoneUnreadable = Boolean(storedPhone) && storedGuestPhone(storedPhone) === null;
  const [guestPhone, setGuestPhone] = useState({
    edited: false,
    e164: null as string | null,
    valid: true,
  });
  const [guestPhoneError, setGuestPhoneError] = useState<string | null>(null);
  const onGuestPhoneChange = useCallback((value: PhoneInputChange) => {
    setGuestPhone({ edited: true, e164: value.e164, valid: value.valid });
    setGuestPhoneError(null);
  }, []);

  const submit = useCallback(
    (event: FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      if (closed) return;
      const form = new FormData(event.currentTarget);
      const text = (key: string) => String(form.get(key) ?? "").trim();
      const guestCount = Number(text("guestCount"));
      const checkIn = text("checkIn");
      const checkOut = text("checkOut");
      const totalRaw = text("total");

      if (!icalLocked) {
        if (!text("guestName")) return setLocalError("Enter the guest's name.");
        if (!websiteLocked) {
          if (!Number.isInteger(guestCount) || guestCount < 1 || guestCount > 50) {
            return setLocalError("Enter between 1 and 50 guests.");
          }
          if (!checkIn || !checkOut) return setLocalError("Choose both dates.");
          if (checkOut <= checkIn) return setLocalError("Check-out must be after check-in.");
        }
      }
      const totalMinor = totalRaw === "" ? null : parseMoneyInput(totalRaw);
      if (!detailsLocked && totalRaw !== "" && totalMinor === null)
        return setLocalError("Enter the total as an amount, such as 975.00.");
      setLocalError(null);
      const sendsGuestPhone = websiteLocked || !icalLocked;
      // Only a value the user typed is refused; an untouched stored number is never re-checked.
      if (sendsGuestPhone && guestPhone.edited && !guestPhone.valid) {
        setGuestPhoneError(PHONE_FORMAT_MESSAGE);
        return;
      }
      const phoneSave = guestPhoneSave({ stored: storedPhone, ...guestPhone });

      const body: Record<string, unknown> = { notes: text("notes") };
      if (websiteLocked) {
        Object.assign(body, {
          guestName: text("guestName"),
          ...phoneSave,
        });
      } else if (!icalLocked) {
        Object.assign(body, {
          guestName: text("guestName"),
          guestEmail: text("guestEmail") || null,
          ...phoneSave,
          guestCount,
          checkIn,
          checkOut,
          status: text("status"),
          totalMinor,
          currency: totalMinor === null ? null : text("currency").toUpperCase(),
        });
        if (mode === "create") body.listingId = text("listingId");
      }
      const payload = new FormData();
      payload.set("payload", JSON.stringify(body));
      startTransition(() => formAction(payload));
    },
    [formAction, icalLocked, mode, websiteLocked, detailsLocked, closed, guestPhone, storedPhone],
  );

  // The notes textarea is native, so its label is linked by id. Pickers link their labels themselves.
  const notesFieldId = useId();
  const serverError = state && !state.ok ? state.error : null;
  const fieldErrors = state && !state.ok ? (state.fields ?? {}) : {};
  const fieldError = (name: string) => fieldErrors[name];
  const conflicts = state && !state.ok ? (state.conflicts ?? []) : [];

  return (
    <form noValidate onSubmit={submit} className="flex flex-col gap-6">
      {icalLocked ? (
        <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
          This stay is imported from an iCal feed. Only notes can change here.
        </p>
      ) : null}
      {websiteLocked ? (
        <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
          This request came from the website, so the dates, guests and total stay as the guest sent
          them. Only notes, the guest name and the phone can change; to change the rest, decline it
          and ask the guest to send a new request.
        </p>
      ) : null}

      {/* Explicit minmax(0, 1fr) columns: a long listing or guest name must not widen a phone column. */}
      <div className="grid grid-cols-[minmax(0,1fr)] gap-5 lg:grid-cols-[repeat(2,minmax(0,1fr))]">
        {mode === "create" && listings ? (
          <Field invalid={Boolean(fieldError("listingId"))}>
            <FieldLabel>Listing</FieldLabel>
            <Select
              name="listingId"
              items={listingChoices(listings ?? [])}
              defaultValue={defaults.listingId}
            >
              <SelectTrigger aria-invalid={fieldError("listingId") ? true : undefined}>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {listings.map((listing) => (
                  <SelectItem key={listing.id} value={listing.id} wrap>
                    {listing.title}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            <FieldError match={Boolean(fieldError("listingId"))}>
              {fieldError("listingId")}
            </FieldError>
          </Field>
        ) : null}
        <Field invalid={Boolean(fieldError("guestName"))}>
          <FieldLabel>Guest name</FieldLabel>
          <Input
            name="guestName"
            defaultValue={defaults.guestName}
            disabled={icalLocked}
            maxLength={120}
            autoComplete="off"
            aria-invalid={fieldError("guestName") ? true : undefined}
          />
          <FieldError match={Boolean(fieldError("guestName"))}>
            {fieldError("guestName")}
          </FieldError>
        </Field>
        <Field invalid={Boolean(fieldError("checkIn") ?? fieldError("checkOut"))}>
          <FieldLabel htmlFor="reservation-stay">Dates</FieldLabel>
          <DateRangePicker
            id="reservation-stay"
            label="Stay dates"
            names={STAY_NAMES}
            labels={STAY_HALVES}
            value={stay}
            onChange={setStay}
            disabled={detailsLocked}
            invalid={Boolean(fieldError("checkIn") ?? fieldError("checkOut"))}
          />
          <FieldError match={Boolean(fieldError("checkIn") ?? fieldError("checkOut"))}>
            {fieldError("checkIn") ?? fieldError("checkOut")}
          </FieldError>
        </Field>
        <Field invalid={Boolean(fieldError("guestCount"))}>
          <FieldLabel>Guests</FieldLabel>
          <Input
            name="guestCount"
            type="number"
            inputMode="numeric"
            min={1}
            max={50}
            defaultValue={defaults.guestCount}
            disabled={detailsLocked}
            aria-invalid={fieldError("guestCount") ? true : undefined}
          />
          <FieldError match={Boolean(fieldError("guestCount"))}>
            {fieldError("guestCount")}
          </FieldError>
        </Field>
        <Field invalid={Boolean(fieldError("status"))}>
          <FieldLabel>Status</FieldLabel>
          <Select
            name="status"
            items={statusChoices(defaults.status)}
            defaultValue={defaults.status}
            disabled={detailsLocked || mode === "edit"}
          >
            <SelectTrigger aria-invalid={fieldError("status") ? true : undefined}>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {statusChoices(defaults.status).map((item) => (
                <SelectItem key={item.value} value={item.value}>
                  {item.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <FieldError match={Boolean(fieldError("status"))}>{fieldError("status")}</FieldError>
        </Field>
        <Field invalid={Boolean(fieldError("guestEmail"))}>
          <FieldLabel>Guest email</FieldLabel>
          <Input
            name="guestEmail"
            type="email"
            defaultValue={defaults.guestEmail}
            disabled={detailsLocked}
            autoComplete="off"
            aria-invalid={fieldError("guestEmail") ? true : undefined}
          />
          <FieldError match={Boolean(fieldError("guestEmail"))}>
            {fieldError("guestEmail")}
          </FieldError>
        </Field>
        <div className="flex min-w-0 flex-col gap-2">
          <PhoneInput
            name="guestPhone"
            label="Guest phone"
            defaultValue={storedGuestPhone(storedPhone)}
            onChange={onGuestPhoneChange}
            disabled={icalLocked || closed}
            error={guestPhoneError ?? fieldError("guestPhone") ?? null}
            describedBy={savedPhoneUnreadable ? "guest-phone-saved" : undefined}
          />
          {savedPhoneUnreadable ? (
            <p id="guest-phone-saved" className="m-0 font-sans text-body-sm text-slate">
              {`The saved number "${storedPhone}" is not a valid phone number. It is kept until you enter a new one.`}
            </p>
          ) : null}
        </div>
        <Field invalid={Boolean(fieldError("totalMinor"))}>
          <FieldLabel>Total</FieldLabel>
          <Input
            name="total"
            inputMode="decimal"
            placeholder="975.00"
            defaultValue={defaults.total}
            disabled={detailsLocked}
            aria-invalid={fieldError("totalMinor") ? true : undefined}
          />
          <FieldError match={Boolean(fieldError("totalMinor"))}>
            {fieldError("totalMinor")}
          </FieldError>
        </Field>
        <Field invalid={Boolean(fieldError("currency"))}>
          <FieldLabel>Currency</FieldLabel>
          <Input
            name="currency"
            maxLength={3}
            defaultValue={defaults.currency}
            disabled={detailsLocked}
            autoCapitalize="characters"
            aria-invalid={fieldError("currency") ? true : undefined}
          />
          <FieldError match={Boolean(fieldError("currency"))}>{fieldError("currency")}</FieldError>
        </Field>
      </div>

      <Field invalid={Boolean(fieldError("notes"))}>
        <FieldLabel htmlFor={notesFieldId}>
          {websiteLocked ? "Guest's note" : "Notes for the team"}
        </FieldLabel>
        <p className="m-0 font-sans text-body-sm text-slate">
          {websiteLocked
            ? "The guest wrote this on their booking page and sees it there. It is read-only here, so staff never change what the guest sees."
            : "Only staff see this. The guest cannot read it."}
        </p>
        <textarea
          id={notesFieldId}
          name="notes"
          defaultValue={defaults.notes}
          maxLength={4000}
          readOnly={websiteLocked || closed}
          aria-invalid={fieldError("notes") ? true : undefined}
          className={cn(textareaClass, websiteLocked && "cursor-not-allowed bg-paper text-slate")}
        />
        <FieldError match={Boolean(fieldError("notes"))}>{fieldError("notes")}</FieldError>
      </Field>

      <div aria-live="polite" className="min-h-5 font-sans text-body-sm text-danger">
        {localError ?? serverError}
      </div>
      {conflicts.length > 0 ? (
        <div role="alert" className="flex flex-col gap-2 rounded-card-sm bg-mist p-4">
          <p className="m-0 font-sans text-body-sm font-medium text-ink">These dates clash with:</p>
          <ul className="m-0 flex list-none flex-col gap-1 p-0 font-mono text-caption uppercase text-slate">
            {conflicts.map((conflict) => (
              <li key={`${conflict.type}-${conflict.id}`}>
                {conflict.type} · {formatDate(conflict.start)} to {formatDate(conflict.end)}
              </li>
            ))}
          </ul>
        </div>
      ) : null}

      {closed ? (
        <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
          This stay is {defaults.status.replaceAll("_", " ")}. Its dates, guests and notes can no
          longer be changed.
        </p>
      ) : (
        <div className="flex flex-wrap justify-end gap-3">
          <ButtonLink
            as={Link}
            href={reservation ? `/reservations/${reservation.id}` : "/reservations"}
            variant="ghost"
          >
            Cancel
          </ButtonLink>
          <Button type="submit" loading={pending}>
            {mode === "create" ? "Add stay" : "Save stay"}
          </Button>
        </div>
      )}
    </form>
  );
}

const textareaClass =
  "w-full rounded-btn-sm border-[1.5px] border-taupe bg-mist px-3 py-2.5 font-sans text-body text-ink focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay";

function statusChoices(current: string) {
  return STATUS_ITEMS.some((item) => item.value === current)
    ? STATUS_ITEMS
    : [
        ...STATUS_ITEMS,
        {
          value: current,
          label: current.replaceAll("_", " ").replace(/^./, (c) => c.toUpperCase()),
        },
      ];
}

function listingChoices(listings: ReservationListingOption[]) {
  return listings.map((listing) => ({ value: listing.id, label: listing.title }));
}
