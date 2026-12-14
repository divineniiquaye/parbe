/*
 * Website request holds (api.md §17.1). A guest's request keeps its dates until `holdExpiresAt`;
 * the API is the authority on expiry (confirm and decline answer `422 hold_expired`), so this is
 * only the countdown the screens show next to the request.
 */

const MINUTE_MS = 60 * 1000;

export function holdCountdown(
  holdExpiresAt: string | null,
  now: number = Date.now(),
): string | null {
  if (!holdExpiresAt) return null;
  const expires = Date.parse(holdExpiresAt);
  if (Number.isNaN(expires)) return null;
  const remaining = expires - now;
  if (remaining <= 0) return "Hold expired";
  const minutes = Math.ceil(remaining / MINUTE_MS);
  if (minutes < 60) return `${minutes}m left`;
  return `${Math.ceil(minutes / 60)}h left`;
}
