// Relative, not "@/": the node test runner loads this file without the app's path aliases.
import {
  ALL_ROLES,
  CLEANING_ROLES,
  GUEST_ROLES,
  MANAGER_ROLES,
  MESSAGE_ROLES,
  OPERATOR_ROLES,
  REVIEW_ROLES,
  type StaffRole,
} from "../../lib/roles.ts";

/*
 * Sidebar entries. Visibility is a UI filter only: each page and API route checks the role again.
 * Order is the order of the sidebar (design-tokens.md §8.8). Messages holds the chat inbox and its
 * waiting badge; there is no separate Chat entry.
 */

export type NavKey =
  | "dashboard"
  | "calendar"
  | "reservations"
  | "guests"
  | "messages"
  | "reviews"
  | "cleaning"
  | "maintenance"
  | "properties"
  | "listings"
  | "experiences"
  | "analytics"
  | "team"
  | "audit"
  | "settings"
  | "integrations";

interface NavEntry {
  key: NavKey;
  label: string;
  href: string;
  roles: readonly StaffRole[];
}

export const NAV: readonly NavEntry[] = [
  { key: "dashboard", label: "Dashboard", href: "/dashboard", roles: ALL_ROLES },
  { key: "calendar", label: "Calendar", href: "/calendar", roles: OPERATOR_ROLES },
  { key: "reservations", label: "Reservations", href: "/reservations", roles: OPERATOR_ROLES },
  { key: "guests", label: "Guests", href: "/guests", roles: GUEST_ROLES },
  { key: "messages", label: "Messages", href: "/messages", roles: MESSAGE_ROLES },
  { key: "reviews", label: "Reviews", href: "/reviews", roles: REVIEW_ROLES },
  { key: "cleaning", label: "Cleaning", href: "/cleaning", roles: CLEANING_ROLES },
  { key: "maintenance", label: "Maintenance & bills", href: "/maintenance", roles: ALL_ROLES },
  { key: "properties", label: "Properties", href: "/properties", roles: ALL_ROLES },
  { key: "listings", label: "Listings", href: "/listings", roles: MANAGER_ROLES },
  { key: "experiences", label: "Experiences", href: "/experiences", roles: MANAGER_ROLES },
  { key: "analytics", label: "Analytics", href: "/analytics", roles: MANAGER_ROLES },
  { key: "team", label: "Team", href: "/team", roles: MANAGER_ROLES },
  { key: "audit", label: "Audit", href: "/audit", roles: MANAGER_ROLES },
  { key: "settings", label: "Settings", href: "/settings", roles: ALL_ROLES },
  {
    key: "integrations",
    label: "Integrations",
    href: "/settings/integrations",
    roles: MANAGER_ROLES,
  },
];

export function activeHref(pathname: string, entries: readonly { href: string }[]): string | null {
  let best: string | null = null;
  for (const { href } of entries) {
    const under = pathname === href || pathname.startsWith(`${href}/`);
    if (under && href.length > (best?.length ?? 0)) best = href;
  }
  return best;
}

export function navFor(role: StaffRole): { key: NavKey; label: string; href: string }[] {
  return NAV.filter((entry) => entry.roles.includes(role)).map(({ key, label, href }) => ({
    key,
    label,
    href,
  }));
}
