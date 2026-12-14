import type { ZodError } from "zod";

/*
 * Every server action returns this shape (development-plan §4). Success either redirects or
 * carries `data`; failure carries a message for the form and, for validation, per-field reasons.
 */
export interface ConflictEntry {
  type: string;
  id: string;
  start: string;
  end: string;
}

export type ActionResult<T = undefined> =
  | { ok: true; data: T }
  | { ok: false; error: string; fields?: Record<string, string>; conflicts?: ConflictEntry[] };

export function invalidInput(error: ZodError): ActionResult<never> {
  const fields: Record<string, string> = {};
  for (const issue of error.issues) {
    const key = issue.path.join(".");
    if (key && fields[key] === undefined) fields[key] = issue.message;
  }
  return { ok: false, error: "Check the highlighted fields.", fields };
}

export function failure(error: string): ActionResult<never> {
  return { ok: false, error };
}
