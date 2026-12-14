import { type ClassValue, clsx } from "clsx";
import { extendTailwindMerge } from "tailwind-merge";

/*
 * tailwind-merge has to know the brand's token names, or it reads `text-caption`
 * as a colour and drops `text-slate`. Keep these lists in sync with
 * @superhost/brand tokens.css (design-tokens.md §3).
 */
const COLORS = [
  "terracotta",
  "sandy",
  "sand",
  "canvas",
  "taupe",
  "mortar",
  "ink",
  "umber",
  "slate",
  "paper",
  "mist",
  "clay",
  "danger",
];
const TEXT_SIZES = [
  "caption",
  "body-sm",
  "body",
  "subheading",
  "subheading-lg",
  "heading-sm",
  "heading",
  "heading-lg",
  "display",
  "display-xl",
];
const RADII = ["btn", "btn-sm", "card", "card-sm", "card-lg", "pill", "tag"];

const twMerge = extendTailwindMerge({
  extend: {
    classGroups: {
      "font-size": [{ text: TEXT_SIZES }],
      "text-color": [{ text: COLORS }],
      "font-family": [{ font: ["display", "sans", "mono"] }],
      "font-weight": [{ font: ["book"] }],
      rounded: [{ rounded: RADII }],
    },
  },
});

export function cn(...inputs: ClassValue[]): string {
  return twMerge(clsx(inputs));
}
