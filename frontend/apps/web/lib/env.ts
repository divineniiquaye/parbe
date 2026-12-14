import "server-only";

/*
 * Public configuration for the guest website (design-tokens.md §6.1). Only NEXT_PUBLIC_* values
 * are read in the browser bundle, and nothing secret. The browser never calls the superhost-api
 * (AGENTS.md §2).
 */

const DEFAULT_ADMIN_URL = "http://localhost:3001";

function trimTrailingSlash(value: string): string {
  return value.endsWith("/") ? value.slice(0, -1) : value;
}

export const adminUrl = trimTrailingSlash(process.env.NEXT_PUBLIC_ADMIN_URL || DEFAULT_ADMIN_URL);

export const contactEmail = (process.env.NEXT_PUBLIC_CONTACT_EMAIL ?? "").trim();
export const contactPhone = (process.env.NEXT_PUBLIC_CONTACT_PHONE ?? "").trim();

export const contactPhoneHref = contactPhone
  ? `tel:${contactPhone.replace(/[^+\d]/g, "")}`
  : undefined;

// Server-only (`api.md` §21.2): the API's `X-Web-Service-Token`, at least 32 characters.
// Never a `NEXT_PUBLIC_*` value and never read in browser code.
export const webServiceToken = (process.env.WEB_SERVICE_TOKEN ?? "").trim();

export const appEnv = (process.env.APP_ENV ?? "").trim();
