/*
 * The in-app feed as plain data: the bell's badge, the live announcement and the local updates made
 * after a row is opened or everything is marked read. The API decides which rows are the guest's;
 * these helpers only change the rows they are given.
 */

export const PAGE_ROWS = 20;

export const NO_NOTIFICATIONS = "No notifications yet.";

export interface FeedRow {
  id: string;
  readAt: string | null;
}

export interface BellBadge {
  label: string;
  srText: string;
}

export function unreadWords(count: number): string {
  return count === 1 ? "1 unread notification" : `${count} unread notifications`;
}

export function bellBadge(count: number): BellBadge | null {
  if (count <= 0) return null;
  return { label: count > 9 ? "9+" : String(count), srText: unreadWords(count) };
}

export function announcement(previous: number | null, next: number): string | null {
  if (previous === null || next <= previous) return null;
  return `You have ${unreadWords(next)}.`;
}

export function applyRead<T extends FeedRow>(
  items: T[],
  ids: readonly string[],
  readAt: string,
): T[] {
  const named = new Set(ids);
  return items.map((item) =>
    named.has(item.id) && item.readAt === null ? { ...item, readAt } : item,
  );
}

export function applyReadAll<T extends FeedRow>(items: T[], readAt: string): T[] {
  return items.map((item) => (item.readAt === null ? { ...item, readAt } : item));
}

export function mergePage<T extends FeedRow>(items: T[], page: { data: T[] }): T[] {
  const seen = new Set(items.map((item) => item.id));
  return [...items, ...page.data.filter((item) => !seen.has(item.id))];
}

export function safeLinkPath(path: string | null): string | null {
  if (path === null || !path.startsWith("/")) return null;
  if (path.startsWith("//") || path.includes("\\")) return null;
  return path;
}
