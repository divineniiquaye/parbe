/*
 * The logic behind PhoneInput (design-tokens.md §9.4, development-plan.md §16.6). Pure: no React, so
 * `node --test` runs it. Only the libphonenumber-js/min functions §16.6 lists are imported. The
 * messages are the §9.4 sentences; the component decides when to show them (blur or submit only).
 */
import {
  AsYouType,
  type CountryCode,
  getCountries,
  getCountryCallingCode,
  parsePhoneNumberFromString,
  type PhoneNumber,
  validatePhoneNumberLength,
} from "libphonenumber-js/min";

export interface CountryItem {
  readonly iso: CountryCode;
  readonly dial: string;
  readonly name: string;
}

export interface PhoneRules {
  readonly required?: boolean;
  readonly allowedPrefixes?: readonly string[];
  readonly countryRuleMessage?: string;
}

export interface PhoneEvaluation {
  readonly e164: string | null;
  readonly country: CountryCode;
  readonly valid: boolean;
  readonly message: string | null;
}

const REQUIRED_MESSAGE = "Enter a phone number.";
const DIGITS_ONLY_MESSAGE = "Use digits only, for example 024 123 4567.";
const INVALID_COUNTRY_MESSAGE = "Choose the country for this number.";
const DEFAULT_RULE_MESSAGE = "This country is not available for this field.";

// Built on first use, not at import: a top-level call would stop bundlers dropping this module from
// apps that import another component of @superhost/ui.
let regionNamesCache: Intl.DisplayNames | undefined;
function regionNames(): Intl.DisplayNames {
  regionNamesCache ??= new Intl.DisplayNames(["en"], { type: "region" });
  return regionNamesCache;
}

let allCountries: readonly CountryItem[] | undefined;

function everyCountry(): readonly CountryItem[] {
  allCountries ??= getCountries()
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
  return allCountries;
}

export function countryItems(allowedPrefixes?: readonly string[]): readonly CountryItem[] {
  const all = everyCountry();
  return allowedPrefixes ? all.filter((item) => allowedPrefixes.includes(item.dial)) : all;
}

export function filterCountryItems(items: readonly CountryItem[], query: string): CountryItem[] {
  const q = query.trim().toLowerCase();
  if (q === "") return [...items];
  const dial = q.replace(/\s+/g, "");
  return items.filter(
    (item) =>
      item.name.toLowerCase().includes(q) ||
      item.iso.toLowerCase() === q ||
      (dial.startsWith("+") && item.dial.startsWith(dial)),
  );
}

export function countryName(country: CountryCode): string {
  return regionNames().of(country) ?? country;
}

export function normalisePhoneText(text: string): string {
  const trimmed = text.trim();
  return trimmed.startsWith("00") ? `+${trimmed.slice(2)}` : trimmed;
}

function parseOrUndefined(text: string, country?: CountryCode): PhoneNumber | undefined {
  try {
    return parsePhoneNumberFromString(text, country);
  } catch {
    return undefined;
  }
}

function lengthProblem(text: string, country: CountryCode) {
  try {
    return validatePhoneNumberLength(text, country);
  } catch {
    return "NOT_A_NUMBER" as const;
  }
}

export function formatAsYouType(text: string, country: CountryCode): string {
  // Letters are dropped: libphonenumber would turn them into digits (vanity numbers).
  const typed = text.replace(/[^\d+ ]/g, "").trimStart();
  const formatter = typed.startsWith("+") ? new AsYouType() : new AsYouType(country);
  return formatter.input(typed);
}

export function pastedPhone(
  text: string,
  country: CountryCode,
): { country: CountryCode; text: string } {
  const typed = normalisePhoneText(text);
  if (typed.startsWith("+")) {
    const parsed = parseOrUndefined(typed);
    if (parsed?.country) return { country: parsed.country, text: parsed.formatNational() };
  }
  return { country, text: formatAsYouType(typed, country) };
}

export function phoneFromValue(
  e164: string | null | undefined,
  fallback: CountryCode,
): { country: CountryCode; text: string } {
  if (!e164) return { country: fallback, text: "" };
  const parsed = parseOrUndefined(e164);
  if (parsed?.country) return { country: parsed.country, text: parsed.formatNational() };
  return { country: fallback, text: e164 };
}

export function deleteBeforeSpace(text: string): string | null {
  return text.length >= 2 && text.endsWith(" ") ? text.slice(0, -2) : null;
}

export function evaluatePhone(
  text: string,
  country: CountryCode,
  rules: PhoneRules = {},
): PhoneEvaluation {
  const typed = normalisePhoneText(text);
  if (typed === "") {
    const required = rules.required === true;
    return {
      e164: null,
      country,
      valid: !required,
      message: required ? REQUIRED_MESSAGE : null,
    };
  }

  const refuse = (message: string): PhoneEvaluation => ({
    e164: null,
    country,
    valid: false,
    message,
  });

  const parsed = parseOrUndefined(typed, country);
  const shown = parsed?.country ?? country;
  const problem = lengthProblem(typed, country);
  if (problem === "NOT_A_NUMBER") return refuse(DIGITS_ONLY_MESSAGE);
  if (problem === "TOO_SHORT") return refuse(`This number is too short for ${countryName(shown)}.`);
  if (problem === "TOO_LONG") return refuse(`This number is too long for ${countryName(shown)}.`);
  if (problem === "INVALID_COUNTRY") return refuse(INVALID_COUNTRY_MESSAGE);
  if (problem) return refuse(`This is not a valid ${countryName(shown)} number.`);

  if (!parsed) return refuse(DIGITS_ONLY_MESSAGE);
  if (!parsed.country) return refuse(INVALID_COUNTRY_MESSAGE);
  if (!parsed.isValid()) {
    return refuse(`This is not a valid ${countryName(parsed.country)} number.`);
  }

  const allowed = rules.allowedPrefixes;
  if (allowed && !allowed.includes(`+${parsed.countryCallingCode}`)) {
    return refuse(rules.countryRuleMessage ?? DEFAULT_RULE_MESSAGE);
  }

  return { e164: parsed.number, country: parsed.country, valid: true, message: null };
}
