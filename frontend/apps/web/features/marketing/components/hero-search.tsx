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

const GUEST_CHOICES = Array.from({ length: 10 }, (_, index) => index + 1);

function guestItems() {
  return Object.fromEntries(
    GUEST_CHOICES.map((count) => [String(count), count === 1 ? "1 guest" : `${count} guests`]),
  );
}

export function HeroSearch({ today }: { today: string }) {
  const router = useRouter();
  const [stay, setStay] = useState<DateRangeValue | null>(null);
  const [guests, setGuests] = useState("2");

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
      router.push(query.size > 0 ? `/homes?${query.toString()}` : "/homes");
    },
    [guests, router, stay],
  );

  return (
    <form
      aria-label="Find a stay"
      onSubmit={submit}
      className="grid gap-4 rounded-card bg-paper p-5 md:grid-cols-[minmax(0,1fr)_11rem_auto] md:items-end md:p-6"
    >
      <div className="flex flex-col gap-2">
        <span className="font-sans text-body-sm font-medium text-ink">Dates</span>
        <DateRangePicker value={stay} onChange={setStay} label="Stay dates" min={today} />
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
      <Button type="submit">Book now</Button>
    </form>
  );
}
