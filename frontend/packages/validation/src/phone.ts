/*
 * Phone helpers (development-plan.md §16.6, providers.md §4.1, design-tokens.md §9.4). Pure, so the
 * server and the browser share them. Only the libphonenumber-js/min functions §16.6 lists are used,
 * and numbers cross every boundary as E.164: `+`, then up to 15 digits, never a national format.
 */
import {
  type CountryCode,
  getCountries,
  getCountryCallingCode,
  parsePhoneNumberFromString,
  validatePhoneNumberLength,
} from "libphonenumber-js/min";
import { z } from "zod";

export type PhoneErrorCode =
  | "NOT_A_NUMBER"
  | "TOO_SHORT"
  | "TOO_LONG"
  | "INVALID_COUNTRY"
  | "invalid";

export type PhoneParse =
  | {
      readonly ok: true;
      readonly e164: string;
      readonly country: CountryCode;
      readonly national: string;
      readonly international: string;
    }
  | { readonly ok: false; readonly code: PhoneErrorCode };

const E164 = /^\+[1-9]\d{7,14}$/;

const GHANA_MOBILE = /^\+233[25]\d{8}$/;

export function parsePhone(raw: string, defaultCountry: CountryCode = "GH"): PhoneParse {
  try {
    // `00` is the international prefix; read it as `+` before parsing (design-tokens.md §9.4).
    const text = raw.trim().replace(/^00/, "+");
    const length = validatePhoneNumberLength(text, defaultCountry);
    if (length === "NOT_A_NUMBER" || length === "TOO_SHORT" || length === "TOO_LONG") {
      return { ok: false, code: length };
    }
    if (length === "INVALID_COUNTRY") return { ok: false, code: "INVALID_COUNTRY" };
    if (length) return { ok: false, code: "invalid" };

    const phone = parsePhoneNumberFromString(text, defaultCountry);
    if (!phone) return { ok: false, code: "NOT_A_NUMBER" };
    if (!phone.country) return { ok: false, code: "INVALID_COUNTRY" };
    if (!phone.isValid()) return { ok: false, code: "invalid" };

    return {
      ok: true,
      e164: phone.number,
      country: phone.country,
      national: phone.formatNational(),
      international: phone.formatInternational(),
    };
  } catch {
    return { ok: false, code: "NOT_A_NUMBER" };
  }
}

export function formatPhone(e164: string): string {
  try {
    return parsePhoneNumberFromString(e164)?.formatInternational() ?? e164;
  } catch {
    return e164;
  }
}

export function isGhanaMobile(e164: string): boolean {
  return GHANA_MOBILE.test(e164);
}

export function matchesPrefix(e164: string, prefixes: readonly string[]): boolean {
  try {
    const phone = parsePhoneNumberFromString(e164);
    return phone !== undefined && prefixes.includes(`+${phone.countryCallingCode}`);
  } catch {
    return false;
  }
}

export interface PhoneCountry {
  readonly iso: CountryCode;
  readonly dial: string;
  readonly name: string;
}

// Built on first use, not at import (see the note in ui phone-input-model.ts).
let regionNamesCache: Intl.DisplayNames | undefined;
function regionNames(): Intl.DisplayNames {
  regionNamesCache ??= new Intl.DisplayNames(["en"], { type: "region" });
  return regionNamesCache;
}

let countryCache: readonly PhoneCountry[] | undefined;

export function phoneCountries(): readonly PhoneCountry[] {
  countryCache ??= getCountries()
    .map((iso) => ({
      iso,
      dial: `+${getCountryCallingCode(iso)}`,
      name: regionNames().of(iso) ?? iso,
    }))
    .toSorted((a, b) => {
      if (a.iso === "GH") return -1;
      if (b.iso === "GH") return 1;
      return a.name.localeCompare(b.name, "en");
    });
  return countryCache;
}

function isRealE164(value: string): boolean {
  if (!E164.test(value)) return false;
  try {
    return parsePhoneNumberFromString(value)?.isValid() === true;
  } catch {
    return false;
  }
}

export const phoneSchema = z.string().refine(isRealE164, {
  message: "Enter a valid phone number, in international format such as +233 24 123 4567.",
});

export const optionalPhoneSchema = z.union([z.literal(""), phoneSchema]);
