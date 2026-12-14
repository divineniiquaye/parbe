import { uuid } from "@superhost/validation";

/*
 * Audit entity types the API writes (api.md §13) and where each one is shown in the admin. Ids
 * are checked as uuids before they become a path, so an odd audit row never builds a bad link.
 */

export const AUDIT_ENTITY_LABELS: Record<string, string> = {
  property: "Property",
  listing: "Listing",
  reservation: "Stay",
  block: "Block",
  cleaning_task: "Cleaning",
  maintenance_ticket: "Ticket",
  member: "Member",
  invitation: "Invitation",
  upload: "Upload",
  organization: "Organization",
  user: "Team member",
  provider_setting: "Integrations",
};

export const AUDIT_ENTITY_TYPES = Object.keys(AUDIT_ENTITY_LABELS);

export function entityHref(entityType: string, entityId: string | null): string | null {
  if (entityType === "block") return "/calendar";
  if (entityType === "member" || entityType === "invitation") return "/team";
  if (entityType === "org" || entityType === "organization") return "/settings";
  if (entityType === "user") return "/team";
  if (entityType === "provider_setting") return "/settings/integrations";
  if (entityId === null || !uuid.safeParse(entityId).success) return null;
  switch (entityType) {
    case "property":
      return `/properties/${entityId}`;
    case "listing":
      return `/listings/${entityId}`;
    case "reservation":
      return `/reservations/${entityId}`;
    case "cleaning_task":
      return `/cleaning/${entityId}`;
    case "maintenance_ticket":
      return `/maintenance/${entityId}`;
    default:
      return null;
  }
}
