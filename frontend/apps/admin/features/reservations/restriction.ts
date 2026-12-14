import type { GuestRestrictionKind } from "@superhost/validation";

/*
 * The sentence a matching restriction shows on a staff stay view (design-tokens.md §8.8). Kept
 * apart from the component so both kinds are covered by a node test; never shown to a guest.
 */
export function restrictionSentence(kind: GuestRestrictionKind): string {
  return kind === "banned"
    ? "This guest is banned from new bookings. Review this booking."
    : "This guest is suspended from new bookings. Review this booking.";
}
