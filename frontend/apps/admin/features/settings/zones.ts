/*
 * Choices offered in the settings form. The API validates the shape of a zone and currency; these
 * lists keep the common ones one click away.
 */

export const CURRENCY_OPTIONS = ["USD", "EUR", "GBP", "CAD", "AUD", "NZD", "JPY"] as const;

export const TIMEZONE_OPTIONS = [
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
  "Africa/Johannesburg",
  "Asia/Dubai",
  "Asia/Singapore",
  "Asia/Tokyo",
  "Australia/Sydney",
  "Pacific/Auckland",
] as const;
