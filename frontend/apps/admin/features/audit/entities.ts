import { uuid } from "@parbe/validation";

/*
 * Audit entity types the API writes, with the label the admin shows and the page that lists each
 * one. Ids are checked as uuids before they become a path, so an odd audit row never builds a bad link.
 */

export const AUDIT_ENTITY_LABELS: Record<string, string> = {
  organization: "Organization",
  member: "Member",
  invitation: "Invitation",
};

export const AUDIT_ENTITY_TYPES = Object.keys(AUDIT_ENTITY_LABELS);

export function entityHref(entityType: string, entityId: string | null): string | null {
  if (entityId !== null && !uuid.safeParse(entityId).success) return null;
  switch (entityType) {
    case "organization":
      return "/settings";
    case "member":
    case "invitation":
      return "/team";
    default:
      return null;
  }
}
