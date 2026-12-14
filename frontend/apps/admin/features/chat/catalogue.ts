/*
 * Ordering for the bot-answer and canned-reply lists (design-tokens.md §8.8: Up/Down buttons).
 * The API sorts by `position` and takes a position 0..999 on PATCH; moving one row swaps its
 * position with its neighbour's, so the catalogue stays a dense order without a second endpoint.
 */

export type MoveDirection = "up" | "down";

export interface PositionedItem {
  id: string;
  position: number;
}

export interface PositionChange {
  id: string;
  position: number;
}

export function movePair(
  items: readonly PositionedItem[],
  index: number,
  direction: MoveDirection,
): PositionChange[] | null {
  const current = items[index];
  if (!current) return null;
  const neighbour = items[index + (direction === "up" ? -1 : 1)];
  if (!neighbour) return null;
  if (current.position === neighbour.position) return null;
  return [
    { id: current.id, position: neighbour.position },
    { id: neighbour.id, position: current.position },
  ];
}
