/*
 * Choices offered in the settings form. The API validates the shape of a zone and currency; these
 * lists keep the common ones one click away (development-plan §4: a select of common IANA zones).
 */

export const CURRENCY_OPTIONS = [
  "GHS",
  "USD",
  "EUR",
  "GBP",
  "CAD",
  "AUD",
  "NZD",
  "MXN",
  "JPY",
] as const;

export const TIMEZONE_OPTIONS = [
  "Africa/Accra",
  "UTC",
  "America/New_York",
  "America/Chicago",
  "America/Denver",
  "America/Los_Angeles",
  "America/Toronto",
  "America/Mexico_City",
  "America/Sao_Paulo",
  "Europe/London",
  "Europe/Paris",
  "Africa/Lagos",
  "Asia/Dubai",
  "Asia/Singapore",
  "Asia/Tokyo",
  "Australia/Sydney",
  "Pacific/Auckland",
] as const;
