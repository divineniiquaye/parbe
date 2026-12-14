"use client";

import { useCallback, useEffect, useMemo, useState } from "react";

import {
  Button,
  buttonClass,
  ButtonLink,
  DatePicker,
  DateRangePicker,
  type DateRangeValue,
  Field,
  FieldLabel,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Sheet,
  SheetContent,
  SheetDescription,
  SheetTitle,
  SheetTrigger,
} from "@superhost/ui";
import type { Quote } from "@superhost/validation";

import { guestsLabel, money, stayLengthLabel, unitLabel } from "../../../lib/format";
import { quoteAction } from "../actions";
import { nightChecker } from "../availability";
import { firstQuoteProblem } from "../errors";

/*
 * The property page's booking panel (design-tokens.md §6): price, dates and access times with
 * unavailable nights disabled, guests, a live quote through a server action, the "no payment now"
 * note and the request button. An apartment uses a date range; a space uses one service date.
 * On phones the same panel sits in a bottom sheet behind a fixed bar.
 */

export interface BookableHome {
  slug: string;
  kind: "apartment" | "space";
  title: string;
  nightlyPriceMinor: number;
  currency: string;
  maxGuests: number;
  minNights: number;
  maxNights: number;
  checkInTime: string;
  checkOutTime: string;
}

export interface PropertyAvailability {
  min: string;
  max: string;
  unavailable: string[];
}

function guestItems(maxGuests: number) {
  const items: Record<string, string> = {};
  for (let count = 1; count <= maxGuests; count += 1) items[String(count)] = guestsLabel(count);
  return items;
}

function minutesOf(time: string): number {
  const [hours = "0", minutes = "0"] = time.split(":");
  return Number(hours) * 60 + Number(minutes);
}

function timeAt(minutes: number): string {
  const hours = Math.floor(minutes / 60) % 24;
  const rest = minutes % 60;
  return `${String(hours).padStart(2, "0")}:${String(rest).padStart(2, "0")}`;
}

function timeChoices(from: string, to: string): string[] {
  const start = minutesOf(from);
  const end = minutesOf(to);
  if (!Number.isFinite(start) || !Number.isFinite(end) || end < start) return [from];
  const choices: string[] = [];
  for (let minutes = start; minutes <= end; minutes += 30) choices.push(timeAt(minutes));
  return choices;
}

function timeItems(choices: string[]) {
  return Object.fromEntries(choices.map((time) => [time, time]));
}

export function BookingPanel({
  property,
  availability,
  initialStay = null,
  initialGuests,
}: {
  property: BookableHome;
  availability: PropertyAvailability;
  initialStay?: DateRangeValue | null;
  initialGuests?: number;
}) {
  const space = property.kind === "space";
  const [stay, setStay] = useState<DateRangeValue | null>(initialStay);
  const [spaceDate, setSpaceDate] = useState<string | null>(initialStay?.from ?? null);
  const [startTime, setStartTime] = useState(property.checkInTime);
  const [endTime, setEndTime] = useState(property.checkOutTime);
  const [guests, setGuests] = useState(
    String(
      Math.min(Math.max(initialGuests ?? (property.maxGuests >= 2 ? 2 : 1), 1), property.maxGuests),
    ),
  );
  const [quote, setQuote] = useState<Quote | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [checking, setChecking] = useState(false);

  const selectedStay = useMemo(
    () => (space ? (spaceDate === null ? null : { from: spaceDate, to: spaceDate }) : stay),
    [space, spaceDate, stay],
  );
  const isNightBusy = useMemo(() => nightChecker(availability.unavailable), [availability]);
  const guestChoices = useMemo(() => guestItems(property.maxGuests), [property.maxGuests]);
  const stayLabels = useMemo(() => ({ from: "Check-in", to: "Check-out" }), []);
  const rules = useMemo(
    () => ({
      minNights: property.minNights,
      maxNights: property.maxNights,
      maxGuests: property.maxGuests,
      kind: property.kind,
    }),
    [property.kind, property.minNights, property.maxNights, property.maxGuests],
  );

  const startChoices = useMemo(
    () =>
      space
        ? timeChoices(property.checkInTime, timeAt(minutesOf(property.checkOutTime) - 30))
        : timeChoices(property.checkInTime, "23:30"),
    [property.checkInTime, property.checkOutTime, space],
  );
  const endChoices = useMemo(
    () =>
      space
        ? timeChoices(timeAt(minutesOf(startTime) + 30), property.checkOutTime)
        : timeChoices("00:00", property.checkOutTime),
    [property.checkOutTime, space, startTime],
  );
  const startItems = useMemo(() => timeItems(startChoices), [startChoices]);
  const endItems = useMemo(() => timeItems(endChoices), [endChoices]);

  useEffect(() => {
    if (selectedStay === null) return;
    let active = true;
    quoteAction({
      propertySlug: property.slug,
      checkIn: selectedStay.from,
      checkOut: selectedStay.to,
      guests: Number(guests),
    })
      .then((result) => {
        if (!active) return;
        if (result.ok) setQuote(result.quote);
        else setError(result.error);
      })
      .catch(() => {
        if (active) setError("We could not check those dates. Try again.");
      })
      .finally(() => {
        if (active) setChecking(false);
      });
    return () => {
      active = false;
    };
  }, [guests, property.slug, selectedStay]);

  const problem = quote ? firstQuoteProblem(quote.problems, rules) : null;
  const timeProblem =
    space && minutesOf(endTime) <= minutesOf(startTime)
      ? "Choose an end time after the start time."
      : null;
  const ready = quote !== null && quote.available && timeProblem === null;

  // A plain document navigation, not `router.push`: the booking page is behind `proxy.ts` and the
  // sign-in page returns to it, which the guest must reach as a fresh server render.
  const bookHref = useMemo(() => {
    if (selectedStay === null) return null;
    const query = new URLSearchParams({
      checkIn: selectedStay.from,
      checkOut: selectedStay.to,
      guests,
      startTime,
      endTime,
    });
    return `/homes/${property.slug}/book?${query.toString()}`;
  }, [endTime, guests, property.slug, selectedStay, startTime]);

  const onStay = useCallback((next: DateRangeValue | null) => {
    setStay(next);
    setQuote(null);
    setError(null);
    setChecking(next !== null);
  }, []);

  const onSpaceDate = useCallback((next: string) => {
    setSpaceDate(next);
    setQuote(null);
    setError(null);
    setChecking(true);
  }, []);

  const onStartTime = useCallback(
    (next: unknown) => {
      if (typeof next !== "string" || next.length === 0) return;
      setStartTime(next);
      if (space && minutesOf(endTime) <= minutesOf(next)) {
        const choices = timeChoices(timeAt(minutesOf(next) + 30), property.checkOutTime);
        setEndTime(choices[0] ?? property.checkOutTime);
      }
    },
    [endTime, property.checkOutTime, space],
  );

  const onEndTime = useCallback((next: unknown) => {
    if (typeof next === "string" && next.length > 0) setEndTime(next);
  }, []);

  const onGuests = useCallback(
    (next: unknown) => {
      if (typeof next !== "string" || next.length === 0) return;
      setGuests(next);
      setQuote(null);
      setError(null);
      setChecking(selectedStay !== null);
    },
    [selectedStay],
  );

  const panel = (
    <div className="flex flex-col gap-5">
      <p className="m-0 flex flex-wrap items-baseline gap-2">
        <span className="font-mono text-subheading-lg text-ink">
          {money(property.nightlyPriceMinor, property.currency)}
        </span>
        <span className="font-sans text-body-sm text-slate">/ {unitLabel(property.kind)}</span>
      </p>

      <div className="flex flex-col gap-2">
        <span className="font-sans text-body-sm font-medium text-ink">
          {space ? "Booking date" : "Dates"}
        </span>
        {space ? (
          <DatePicker
            value={spaceDate}
            onChange={onSpaceDate}
            label="Booking date"
            min={availability.min}
            max={availability.max}
            isDateDisabled={isNightBusy}
          />
        ) : (
          <DateRangePicker
            value={stay}
            onChange={onStay}
            label="Stay dates"
            labels={stayLabels}
            unit="night"
            numberOfMonths={1}
            min={availability.min}
            max={availability.max}
            isDateDisabled={isNightBusy}
            minNights={property.minNights}
            maxNights={property.maxNights}
          />
        )}
      </div>

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-1 xl:grid-cols-2">
        <Field>
          <FieldLabel>{space ? "Start time" : "Arrival time"}</FieldLabel>
          <Select items={startItems} value={startTime} onValueChange={onStartTime}>
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {startChoices.map((time) => (
                <SelectItem key={time} value={time}>
                  {time}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <Field>
          <FieldLabel>{space ? "End time" : "Departure time"}</FieldLabel>
          <Select items={endItems} value={endTime} onValueChange={onEndTime}>
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {endChoices.map((time) => (
                <SelectItem key={time} value={time}>
                  {time}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
      </div>

      <p className="m-0 font-sans text-body-sm text-slate">
        {space
          ? `Access ${property.checkInTime}–${property.checkOutTime}.`
          : `Arrive from ${property.checkInTime}, leave by ${property.checkOutTime}.`}
      </p>

      <Field>
        <FieldLabel>Guests</FieldLabel>
        <Select items={guestChoices} value={guests} onValueChange={onGuests}>
          <SelectTrigger>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {Object.entries(guestChoices).map(([value, label]) => (
              <SelectItem key={value} value={value}>
                {label}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </Field>

      <div aria-live="polite" className="min-h-6">
        {checking ? (
          <p className="m-0 font-sans text-body-sm text-slate">Checking these dates…</p>
        ) : error ? (
          <p className="m-0 font-sans text-body-sm text-danger">{error}</p>
        ) : timeProblem ? (
          <p className="m-0 font-sans text-body-sm text-danger">{timeProblem}</p>
        ) : quote && problem ? (
          <p className="m-0 font-sans text-body-sm text-danger">{problem}</p>
        ) : quote ? (
          <dl className="m-0 flex flex-col gap-2 border-t border-mortar pt-4">
            <div className="flex items-baseline justify-between gap-3">
              <dt className="m-0 font-sans text-body-sm text-slate">
                {quote.lineItems[0]?.label ?? stayLengthLabel(quote.nights, property.kind)}
              </dt>
              <dd className="m-0 font-mono text-body-sm text-ink">
                {money(quote.lineItems[0]?.amountMinor ?? quote.totalMinor, quote.currency)}
              </dd>
            </div>
            <div className="flex items-baseline justify-between gap-3 border-t border-mortar pt-2">
              <dt className="m-0 font-sans text-body font-medium text-ink">Total</dt>
              <dd className="m-0 font-mono text-body text-ink">
                {money(quote.totalMinor, quote.currency)}
              </dd>
            </div>
            {quote.payment.required ? (
              <p className="m-0 font-sans text-body-sm text-slate">
                Payment is arranged with us after we confirm.
              </p>
            ) : null}
          </dl>
        ) : (
          <p className="m-0 font-sans text-body-sm text-slate">
            {space ? "Choose a date" : "Choose your dates"} to see the total.
          </p>
        )}
      </div>

      <p className="m-0 font-sans text-body-sm text-slate">
        No payment now. We confirm within 24 hours, then you pay securely online.
      </p>

      {ready && bookHref ? (
        <ButtonLink href={bookHref} className="w-full">
          Request to book
        </ButtonLink>
      ) : (
        <Button disabled className="w-full">
          Request to book
        </Button>
      )}
    </div>
  );

  return (
    <div id="book">
      <div className="hidden lg:sticky lg:top-28 lg:block lg:self-start">
        <div className="rounded-card bg-paper p-6">{panel}</div>
      </div>

      <div className="fixed inset-x-0 bottom-0 z-40 border-t border-mortar bg-paper px-4 py-3 lg:hidden">
        <div className="mx-auto flex max-w-[calc(var(--container-page)+3rem)] items-center justify-between gap-4">
          <p className="m-0 flex items-baseline gap-2">
            <span className="font-mono text-body text-ink">
              {money(property.nightlyPriceMinor, property.currency)}
            </span>
            <span className="font-sans text-body-sm text-slate">/ {unitLabel(property.kind)}</span>
          </p>
          <Sheet>
            <SheetTrigger className={buttonClass({ variant: "ghost", size: "sm" })}>
              {space ? "Check date" : "Check dates"}
            </SheetTrigger>
            <SheetContent side="bottom" className="max-h-[90dvh] p-6">
              <SheetTitle className="pr-12 font-sans text-subheading font-medium text-ink">
                Book {property.title}
              </SheetTitle>
              <SheetDescription className="sr-only">
                Choose your date, times and guests, then send a request.
              </SheetDescription>
              <div className="mt-5">{panel}</div>
            </SheetContent>
          </Sheet>
        </div>
      </div>
    </div>
  );
}
