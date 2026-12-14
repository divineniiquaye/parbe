import type { AuthCapabilities } from "./types";

/*
 * What `GET /v1/public/capabilities` says (api.md §15, §32.10), read defensively. Pure, so the
 * server call in `./capabilities` and the tests share it. A failed call or a malformed body means
 * nothing is offered: no codes, no phone tab.
 */

export const NO_CAPABILITIES: AuthCapabilities = {
  emailCodes: false,
  smsCodes: false,
  smsCodeCountries: [],
  bookings: false,
};

const CALLING_CODE = /^\+\d{1,4}$/;

export function capabilityFlags(body: unknown): AuthCapabilities {
  if (typeof body !== "object" || body === null || Array.isArray(body)) return NO_CAPABILITIES;
  const record = body as Record<string, unknown>;
  const smsCodes = record.smsCodes === true;
  const listed = record.smsCodeCountries;
  let smsCodeCountries: string[] = [];
  if (smsCodes) {
    smsCodeCountries = Array.isArray(listed)
      ? listed.filter(
          (value): value is string => typeof value === "string" && CALLING_CODE.test(value),
        )
      : ["+233"];
  }
  return {
    emailCodes: record.emailCodes === true,
    smsCodes,
    smsCodeCountries,
    bookings: record.bookings === true,
  };
}
