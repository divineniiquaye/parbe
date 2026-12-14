import type { Quote, QuoteLineItem } from "@superhost/validation";

/*
 * The "no platform fees" claim on the homepage (design-tokens.md §6.1, item 4) is only true while
 * the public quote charges for nights alone. `QuoteLineItem.kind` is the contract's single line
 * kind (api.md §15); this module names the promise in code so a test can hold the API to it.
 */

export const QUOTE_LINE_KINDS: readonly QuoteLineItem["kind"][] = ["nights"];

export function hasNoFeeLines(quote: Pick<Quote, "lineItems">): boolean {
  return quote.lineItems.every((item) => QUOTE_LINE_KINDS.includes(item.kind));
}
