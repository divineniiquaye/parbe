"use client";

import { useRouter } from "next/navigation";
import { useCallback, useMemo, useState } from "react";

import {
  Button,
  DateRangePicker,
  type DateRangeValue,
  Field,
  FieldLabel,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@superhost/ui";

/*
 * The `/homes` filter bar (design-tokens.md §6): one stay through DateRangePicker, a guests Select
 * and "Find apartments". The chosen values go into the URL, so a filtered list is shareable and the
 * server component does the fetching (api.md §15, `?checkIn&checkOut&guests`).
 */

const GUEST_CHOICES = Array.from({ length: 10 }, (_, index) => index + 1);

function guestItems() {
  return Object.fromEntries(
    GUEST_CHOICES.map((count) => [String(count), count === 1 ? "1 guest" : `${count} guests`]),
  );
}

export interface HomesFilterValues {
  stay: DateRangeValue | null;
  guests: number;
}

export function HomesFilters({
  initial,
  today,
  basePath = "/homes",
  buttonLabel = "Find apartments",
  ariaLabel = "Filter apartments",
  unit = "night",
}: {
  initial: HomesFilterValues;
  today: string;
  basePath?: string;
  buttonLabel?: string;
  ariaLabel?: string;
  unit?: "day" | "night";
}) {
  const router = useRouter();
  const [stay, setStay] = useState<DateRangeValue | null>(initial.stay);
  const [guests, setGuests] = useState(String(initial.guests));

  const items = useMemo(() => guestItems(), []);

  const onGuests = useCallback((next: unknown) => {
    if (typeof next === "string" && next.length > 0) setGuests(next);
  }, []);

  const submit = useCallback(
    (event: React.FormEvent<HTMLFormElement>) => {
      event.preventDefault();
      const query = new URLSearchParams();
      if (stay) {
        query.set("checkIn", stay.from);
        query.set("checkOut", stay.to);
      }
      if (guests !== "1") query.set("guests", guests);
      router.push(query.size > 0 ? `${basePath}?${query.toString()}` : basePath);
    },
    [basePath, guests, router, stay],
  );

  return (
    <form
      aria-label={ariaLabel}
      onSubmit={submit}
      className="grid gap-4 md:grid-cols-[minmax(0,1fr)_12rem_auto] md:items-end"
    >
      <div className="flex flex-col gap-2">
        <span className="font-sans text-body-sm font-medium text-ink">Dates</span>
        <DateRangePicker
          value={stay}
          onChange={setStay}
          label="Stay dates"
          unit={unit}
          min={today}
        />
      </div>
      <Field>
        <FieldLabel>Guests</FieldLabel>
        <Select items={items} value={guests} onValueChange={onGuests}>
          <SelectTrigger>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {GUEST_CHOICES.map((count) => (
              <SelectItem key={count} value={String(count)}>
                {count === 1 ? "1 guest" : `${count} guests`}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </Field>
      <Button type="submit">{buttonLabel}</Button>
    </form>
  );
}
