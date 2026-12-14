import { VISIT_PATH_MAX } from "./limits.ts";

/*
 * The page path the visit beacon may name (`data-model.md` §10.9.4, `api.md` §27). The beacon runs
 * in the browser and the route re-runs this on the server, so a hand-made request can never send a
 * booking ref, a review token or a query string upstream either.
 */

export const OTHER_PATH = "/other";

export function normaliseVisitPath(raw: string): string {
  const withoutQuery = raw.split(/[?#]/, 1)[0] ?? "";
  const lowered = withoutQuery.toLowerCase();
  const trimmed = lowered.length > 1 ? lowered.replace(/\/+$/, "") : lowered;
  const path = trimmed === "" ? "/" : trimmed;

  if (path === "/bookings" || path.startsWith("/bookings/")) {
    return "/bookings";
  }
  if (path === "/reviews" || path.startsWith("/reviews/")) {
    return "/reviews";
  }
  return path.length > VISIT_PATH_MAX ? OTHER_PATH : path;
}
