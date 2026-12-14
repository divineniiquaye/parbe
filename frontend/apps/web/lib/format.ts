import {
  type PropertyKind,
  type PublicLocation,
  type SpaceType,
  spaceTypeLabel,
} from "@superhost/validation";

/*
 * Small presentation helpers shared by the guest pages (design-tokens.md §6). Dates arrive as ISO
 * calendar days ("YYYY-MM-DD") and money as integer minor units, exactly as api.md §15/§16 sends
 * them; nothing here reads the clock or a time zone, so server and client agree.
 */

const ISO_DAY = /^(\d{4})-(\d{2})-(\d{2})$/;

function utcDay(iso: string): Date | null {
  const match = ISO_DAY.exec(iso);
  if (!match) return null;
  return new Date(Date.UTC(Number(match[1]), Number(match[2]) - 1, Number(match[3])));
}

const DAY = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
  year: "numeric",
  timeZone: "UTC",
});

const DAY_MONTH = new Intl.DateTimeFormat("en-GB", {
  day: "numeric",
  month: "short",
  timeZone: "UTC",
});

const WEEKDAY_DAY_MONTH = new Intl.DateTimeFormat("en-GB", {
  weekday: "short",
  day: "numeric",
  month: "short",
  timeZone: "UTC",
});

export function dateLabel(iso: string): string {
  const date = utcDay(iso);
  return date ? DAY.format(date) : iso;
}

export function shortDateLabel(iso: string): string {
  const date = utcDay(iso);
  return date ? WEEKDAY_DAY_MONTH.format(date).replace(/^([A-Za-z]+),\s/, "$1 ") : iso;
}

export function stayRangeLabel(checkIn: string, checkOut: string): string {
  const from = utcDay(checkIn);
  const to = utcDay(checkOut);
  if (!from || !to) return `${checkIn} – ${checkOut}`;
  if (checkIn === checkOut) return DAY.format(from);
  const sameMonth =
    from.getUTCFullYear() === to.getUTCFullYear() && from.getUTCMonth() === to.getUTCMonth();
  return sameMonth
    ? `${DAY_MONTH.format(from)} – ${DAY.format(to)}`
    : `${DAY.format(from)} – ${DAY.format(to)}`;
}

export function money(minor: number, currency: string): string {
  const sign = minor < 0 ? "-" : "";
  const absolute = Math.abs(Math.trunc(minor));
  const whole = Math.floor(absolute / 100).toLocaleString("en-GH");
  const cents = absolute % 100;
  return `${sign}${currency} ${whole}${cents === 0 ? "" : `.${String(cents).padStart(2, "0")}`}`;
}

export function factsLine(input: {
  kind?: PropertyKind;
  spaceType?: SpaceType | null;
  bedrooms: number;
  bathrooms: number;
  maxGuests: number;
}): string {
  const guests = `${input.maxGuests} ${input.maxGuests === 1 ? "guest" : "guests"}`;
  if (input.kind === "space") {
    return `${spaceTypeLabel(input.spaceType)} · up to ${guests}`;
  }
  const bedrooms = `${input.bedrooms} ${input.bedrooms === 1 ? "bedroom" : "bedrooms"}`;
  const bathrooms = `${input.bathrooms} ${input.bathrooms === 1 ? "bath" : "baths"}`;
  return `${bedrooms} · ${bathrooms} · up to ${guests}`;
}

export function locationLabel(location: PublicLocation): string {
  const parts = [location.neighbourhood, location.city]
    .map((part) => part.trim())
    .filter((part) => part.length > 0);
  return parts.join(" · ").toUpperCase();
}

export function nightsLabel(nights: number): string {
  return `${nights} ${nights === 1 ? "night" : "nights"}`;
}

export function unitLabel(kind?: PropertyKind): "day" | "night" {
  return kind === "space" ? "day" : "night";
}

export function stayLengthLabel(count: number, kind?: PropertyKind): string {
  const unit = unitLabel(kind);
  return `${count} ${count === 1 ? unit : `${unit}s`}`;
}

export function guestsLabel(guests: number): string {
  return `${guests} ${guests === 1 ? "guest" : "guests"}`;
}

export function locationText(location: PublicLocation): string {
  const parts = [location.neighbourhood, location.city, location.region]
    .map((part) => part.trim())
    .filter((part) => part.length > 0);
  return parts.join(", ");
}
