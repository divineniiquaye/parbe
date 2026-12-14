/*
 * The `?service=` prefill of the contact form (design-tokens.md §8.5). Pure on purpose: no React,
 * no imports, so `prefill.test.ts` runs under `node --test`. The caller passes the service list
 * (the experiences page's catalogue), so this module never imports another feature.
 */

export const SERVICE_SUBJECT = "Guest experiences and services";

export const MAX_SERVICE_LENGTH = 64;

export interface ServiceOption {
  slug: string;
  title: string;
}

export interface ServicePrefill {
  subject: string;
  message: string;
}

export function resolveServicePrefill(
  query: { subject?: string; service?: string },
  services: readonly ServiceOption[],
): ServicePrefill | null {
  const { service, subject } = query;
  if (typeof service !== "string" || service.length === 0) return null;
  if (service.length > MAX_SERVICE_LENGTH) return null;
  if (subject !== undefined && subject !== SERVICE_SUBJECT) return null;

  const option = services.find((candidate) => candidate.slug === service);
  if (!option) return null;

  return {
    subject: SERVICE_SUBJECT,
    message: `I would like to ask about: ${option.title}.\n\nDates:\nNumber of guests:`,
  };
}
