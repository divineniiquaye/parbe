import type { ActionResult } from "@/lib/action-result";
import { ApiError } from "@/lib/api";

/*
 * Turns an API error envelope into the sentence a person reads. Unknown errors are rethrown so
 * framework redirects and real bugs are never swallowed. Messages never include internals or secrets.
 */

const RULE_MESSAGE: Record<string, string> = {
  last_owner: "An organization needs at least one owner.",
};

export function describeApiError(error: ApiError): string {
  if (error.status === 403) return "Your role cannot do that.";
  if (error.status === 404) return "That item no longer exists or is not visible to you.";
  if (error.status === 409) return "That already exists.";
  if (error.status === 422) {
    const rule = typeof error.details?.rule === "string" ? error.details.rule : "";
    return RULE_MESSAGE[rule] ?? "That change cannot be saved as entered.";
  }
  if (error.status === 400) return "Check the highlighted fields.";
  return "Something went wrong. Try again.";
}

export function actionFailure(error: unknown): ActionResult<never> {
  if (!(error instanceof ApiError)) throw error;
  const fields = validationFields(error);
  return {
    ok: false,
    error: describeApiError(error),
    ...(fields ? { fields } : {}),
  };
}

function validationFields(error: ApiError): Record<string, string> | undefined {
  if (error.status !== 400) return undefined;
  const raw = error.details?.fields;
  if (!raw || typeof raw !== "object") return undefined;
  const entries = Object.entries(raw).filter(
    (entry): entry is [string, string] => typeof entry[1] === "string",
  );
  return entries.length > 0 ? Object.fromEntries(entries) : undefined;
}
