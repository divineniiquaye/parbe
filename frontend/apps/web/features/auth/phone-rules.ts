import type { PhoneInputChange } from "@superhost/ui";
import { isGhanaMobile, matchesPrefix, phoneCountries } from "@superhost/validation";

/*
 * Which numbers the phone-code tab may send a code to (design-tokens.md §9.4, providers.md §4.1,
 * api.md §32.10). The PhoneInput refuses a country outside `smsCodeCountries` as the user types; the
 * form checks again on submit, so no code is requested for a refused number. Pure, so `node --test`
 * runs it.
 */

export const GHANA_PREFIX = "+233";

export const SMS_GHANA_MESSAGE = "SMS codes work for Ghana mobile numbers. Use email instead.";

export const SMS_OTHER_MESSAGE = "SMS codes are not available for this country. Use email instead.";

const CHOOSE_COUNTRY_MESSAGE = "Choose the country for this number.";

export function smsCountryMessage(prefixes: readonly string[]): string {
  return prefixes.length === 1 && prefixes[0] === GHANA_PREFIX
    ? SMS_GHANA_MESSAGE
    : SMS_OTHER_MESSAGE;
}

export function smsCodeNumber(e164: string | null, prefixes: readonly string[]): string | null {
  if (e164 === null || !matchesPrefix(e164, prefixes)) return null;
  if (matchesPrefix(e164, [GHANA_PREFIX]) && !isGhanaMobile(e164)) return null;
  return e164;
}

export function callingCodeOf(typed: string): string | null {
  const compact = typed.replace(/[\s().-]/g, "");
  const international = compact.startsWith("00") ? `+${compact.slice(2)}` : compact;
  if (!international.startsWith("+")) return null;
  const digits = international.slice(1).replace(/\D/g, "");
  let best: string | null = null;
  for (const { dial } of phoneCountries()) {
    if (digits.startsWith(dial.slice(1)) && (best === null || dial.length > best.length)) {
      best = dial;
    }
  }
  return best;
}

export function phoneSubmitMessage(
  typed: string,
  reading: PhoneInputChange,
  prefixes: readonly string[],
): string | null {
  if (typed.trim() === "") return "Enter a phone number.";

  let dial: string | null;
  let countryName: string | undefined;
  if (/^\s*(\+|00)/.test(typed)) {
    dial = callingCodeOf(typed);
    if (dial === null) return CHOOSE_COUNTRY_MESSAGE;
    countryName = phoneCountries().find((item) => item.dial === dial)?.name;
  } else {
    const country = phoneCountries().find((item) => item.iso === reading.country);
    dial = country?.dial ?? null;
    countryName = country?.name;
  }
  if (dial === null || !prefixes.includes(dial)) return smsCountryMessage(prefixes);

  if (!reading.valid) return `This is not a valid ${countryName ?? reading.country} number.`;
  if (reading.e164 === null) return "Enter a phone number.";
  return smsCodeNumber(reading.e164, prefixes) === null ? smsCountryMessage(prefixes) : null;
}
