/*
 * The log's stick-to-bottom rule (design-tokens.md §8.6). The log follows new content only while the
 * reader is within 80 px of the bottom. Otherwise the first unseen message is remembered and a
 * NEW MESSAGE pill is shown. The visitor's own sends always scroll; a new automatic answer scrolls
 * so its first line is at the top. Pure: the panel performs the scroll the step asks for.
 */

export const NEAR_BOTTOM_PX = 80;

export function isNearBottom(distancePx: number): boolean {
  return distancePx <= NEAR_BOTTOM_PX;
}

export interface StickState {
  unseenSeq: number | null;
}

export const INITIAL_STICK: StickState = { unseenSeq: null };

export type StickEvent =
  | {
      type: "content";
      firstNewSeq: number;
      autoStartSeq: number | null;
      own: boolean;
      initial: boolean;
      atBottom: boolean;
    }
  | { type: "scrolled"; atBottom: boolean }
  | { type: "jumped" };

export type StickScroll = { kind: "bottom" } | { kind: "item"; seq: number } | null;

export interface StickStep {
  state: StickState;
  scroll: StickScroll;
}

export function stickStep(state: StickState, event: StickEvent): StickStep {
  switch (event.type) {
    case "content": {
      if (event.initial || event.own || event.atBottom) {
        const scroll: StickScroll =
          event.autoStartSeq !== null && !event.initial
            ? { kind: "item", seq: event.autoStartSeq }
            : { kind: "bottom" };
        return { state: { unseenSeq: null }, scroll };
      }
      return { state: { unseenSeq: state.unseenSeq ?? event.firstNewSeq }, scroll: null };
    }
    case "scrolled":
      return { state: event.atBottom ? { unseenSeq: null } : state, scroll: null };
    case "jumped":
      return { state: { unseenSeq: null }, scroll: null };
  }
}
