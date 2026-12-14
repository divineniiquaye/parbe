import type { PublicExperience } from "@superhost/validation";

/*
 * How an experience row is shown to a guest (design-tokens.md §6, §8.3; api.md §31). Pure functions
 * over the API's own fields, so `node --test` covers the price rules without a server: a fixed item
 * with a usable price reads `From <currency> <amount>`, everything else reads `PRICE ON REQUEST`.
 */

export const MAX_FEATURED_EXPERIENCES = 12;

export const PRICE_ON_REQUEST = "PRICE ON REQUEST";

const CURRENCY = /^[A-Z]{3}$/;

function usablePrice(experience: PublicExperience): number | null {
  const { priceMinor } = experience;
  if (typeof priceMinor !== "number" || !Number.isFinite(priceMinor)) return null;
  const minor = Math.trunc(priceMinor);
  return minor > 0 ? minor : null;
}

function usableCurrency(experience: PublicExperience): string | null {
  const currency = experience.currency.trim();
  return CURRENCY.test(currency) ? currency : null;
}

function amount(minor: number, currency: string): string {
  const whole = Math.floor(minor / 100).toLocaleString("en-GH");
  const cents = String(minor % 100).padStart(2, "0");
  return `${currency} ${whole}.${cents}`;
}

export function experiencePriceLine(experience: PublicExperience): string {
  if (experience.pricingMode !== "fixed") return PRICE_ON_REQUEST;
  const price = usablePrice(experience);
  const currency = usableCurrency(experience);
  if (price === null || currency === null) return PRICE_ON_REQUEST;
  return `From ${amount(price, currency)}`;
}

export function bookingExperiencePrice(experience: PublicExperience): string {
  if (experience.pricingMode !== "fixed") return PRICE_ON_REQUEST;
  const price = usablePrice(experience);
  const currency = usableCurrency(experience);
  if (price === null || currency === null) return PRICE_ON_REQUEST;
  return amount(price, currency);
}

export function experiencesInCurrency(
  experiences: readonly PublicExperience[],
  currency: string,
): PublicExperience[] {
  return experiences.filter((experience) => experience.currency === currency);
}

export function featuredExperiences(experiences: readonly PublicExperience[]): PublicExperience[] {
  return experiences.slice(0, MAX_FEATURED_EXPERIENCES);
}

export function experiencePhoto(experience: PublicExperience): string | null {
  const url = experience.imageUrl?.trim() ?? "";
  return url.length > 0 ? url : null;
}

export function experienceAlt(experience: PublicExperience): string {
  const title = experience.title.trim();
  return title.length > 0 ? title : "Experience";
}

export function fixedExperienceTotal(
  experiences: readonly PublicExperience[],
  selectedIds: readonly string[],
): number {
  const selected = new Set(selectedIds);
  let total = 0;
  for (const experience of experiences) {
    if (!selected.has(experience.id)) continue;
    if (experience.pricingMode !== "fixed") continue;
    const price = usablePrice(experience);
    if (price !== null) total += price;
  }
  return total;
}

export function requestTotal(
  stayTotalMinor: number,
  experiences: readonly PublicExperience[],
  selectedIds: readonly string[],
): number {
  return stayTotalMinor + fixedExperienceTotal(experiences, selectedIds);
}

export function hasPriceOnRequest(experiences: readonly PublicExperience[]): boolean {
  return experiences.some((experience) => bookingExperiencePrice(experience) === PRICE_ON_REQUEST);
}
