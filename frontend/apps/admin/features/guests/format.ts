/*
 * Display helpers for the guest screens. Dates arrive as calendar days or RFC 3339 instants; the
 * org timezone decides which day an instant fell on (data-model.md §10.1.5).
 */

export function formatSeenOn(instant: string, timeZone: string): string {
  try {
    return new Intl.DateTimeFormat("en-GB", {
      timeZone,
      day: "numeric",
      month: "short",
      year: "numeric",
    }).format(new Date(instant));
  } catch {
    return instant.slice(0, 10);
  }
}

export function pointsLabel(points: number): string {
  return points > 0 ? `+${points}` : String(points);
}
