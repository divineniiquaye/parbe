import type { ActionResult, ConflictEntry } from "@/lib/action-result";
import { ApiError } from "@/lib/api";

/*
 * Turns an API error envelope (api.md §0.3) into the sentence a host reads. Unknown errors are
 * rethrown so framework redirects and real bugs are never swallowed. Messages never include
 * internals or secrets.
 */

const RULE_MESSAGE: Record<string, string> = {
  last_owner: "An organization needs at least one owner.",
  invalid_transition: "That change is not allowed from the current status.",
  checklist_incomplete: "Finish the checklist before marking this done.",
  property_archived: "This property is archived. Restore it before adding stays.",
  listing_has_reservations: "This listing has stays. Pause it instead of deleting it.",
  ical_managed: "This entry comes from an iCal feed. Change it in the source calendar.",
  ical_not_configured: "Add an iCal import URL to this listing first.",
  too_many_guests: "More guests than this property allows.",
  invalid_assignee: "That person cannot be assigned here.",
};

export function describeApiError(error: ApiError): string {
  if (error.status === 403) return "Your role cannot do that.";
  if (error.status === 404) return "That item no longer exists or is not visible to you.";
  if (error.status === 409 && error.code === "CALENDAR_CONFLICT") {
    return "These dates overlap an existing stay or block.";
  }
  if (error.status === 409) return "That already exists.";
  if (error.status === 422) {
    const rule = typeof error.details?.rule === "string" ? error.details.rule : "";
    return RULE_MESSAGE[rule] ?? "That change cannot be saved as entered.";
  }
  if (error.status === 502) return "The calendar could not be fetched. Try again later.";
  if (error.status === 400) return "Check the highlighted fields.";
  return "Something went wrong. Try again.";
}

export function actionFailure(error: unknown): ActionResult<never> {
  if (!(error instanceof ApiError)) throw error;
  const fields = validationFields(error);
  const conflicts = conflictEntries(error);
  return {
    ok: false,
    error: describeApiError(error),
    ...(fields ? { fields } : {}),
    ...(conflicts ? { conflicts } : {}),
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

function conflictEntries(error: ApiError): ConflictEntry[] | undefined {
  if (error.code !== "CALENDAR_CONFLICT") return undefined;
  const raw = error.details?.conflicts;
  if (!Array.isArray(raw)) return undefined;
  const entries = raw.filter(
    (item): item is ConflictEntry =>
      typeof item === "object" &&
      item !== null &&
      typeof (item as ConflictEntry).type === "string" &&
      typeof (item as ConflictEntry).id === "string" &&
      typeof (item as ConflictEntry).start === "string" &&
      typeof (item as ConflictEntry).end === "string",
  );
  return entries.length > 0 ? entries : undefined;
}
