// Relative, not "@/": the node test runner loads this file without the app's path aliases.
import { ALL_ROLES, type StaffRole, TEAM_ROLES } from "../../lib/roles.ts";

/*
 * Sidebar entries. Visibility is a UI filter only: each page and API route checks the role again.
 * Add an entry here together with its page; keep the role list in step with the API's checks.
 */

export type NavKey = "dashboard" | "team" | "audit" | "settings";

interface NavEntry {
  key: NavKey;
  label: string;
  href: string;
  roles: readonly StaffRole[];
}

export const NAV: readonly NavEntry[] = [
  { key: "dashboard", label: "Dashboard", href: "/dashboard", roles: ALL_ROLES },
  { key: "team", label: "Team", href: "/team", roles: TEAM_ROLES },
  { key: "audit", label: "Audit log", href: "/audit", roles: TEAM_ROLES },
  { key: "settings", label: "Settings", href: "/settings", roles: ALL_ROLES },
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
