import { Children, isValidElement, type ReactNode } from "react";

import { cn } from "@superhost/ui";

/*
 * Column spans for the last row of a grid. Every class is spelled out so Tailwind sees it. The
 * array index is the span minus one, so `[0]` is a single column.
 *
 * The 3xl step is written `min-[120rem]:` (= 1920px), not `3xl:`. Tailwind v4 sorts px breakpoints
 * ahead of rem ones, so `--breakpoint-3xl: 1920px` lands before `xl: 80rem` and loses at 1920px and
 * up. Tokens are L1's (packages/brand): `--breakpoint-3xl` should become 120rem; until then this is
 * the workaround.
 */
const TILE_SM = ["sm:col-span-1", "sm:col-span-2"];
const TILE_XL = ["xl:col-span-1", "xl:col-span-2", "xl:col-span-3", "xl:col-span-4"];
const TILE_3XL = [
  "min-[120rem]:col-span-1",
  "min-[120rem]:col-span-2",
  "min-[120rem]:col-span-3",
  "min-[120rem]:col-span-4",
  "min-[120rem]:col-span-5",
  "min-[120rem]:col-span-6",
];
const PANEL_XL = ["xl:col-span-1", "xl:col-span-2"];
const PANEL_3XL = ["min-[120rem]:col-span-1", "min-[120rem]:col-span-2", "min-[120rem]:col-span-3"];

const TILE_GRID =
  "grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4 xl:gap-4 min-[120rem]:grid-cols-6";
const PANEL_GRID = "grid grid-cols-1 gap-4 xl:grid-cols-2 xl:gap-6 min-[120rem]:grid-cols-3";

function spanOf(classes: readonly string[], cols: number, index: number, count: number): string {
  const left = count % cols;
  const pick = index === count - 1 && left > 0 ? cols - left : 0;
  return classes[pick] ?? "";
}

function cellClass(variant: "tiles" | "panels", index: number, count: number): string {
  if (variant === "tiles") {
    return cn(
      spanOf(TILE_SM, 2, index, count),
      spanOf(TILE_XL, 4, index, count),
      spanOf(TILE_3XL, 6, index, count),
    );
  }
  return cn(spanOf(PANEL_XL, 2, index, count), spanOf(PANEL_3XL, 3, index, count));
}

export function FillGrid({
  variant,
  children,
}: {
  variant: "tiles" | "panels";
  children: ReactNode;
}) {
  const items = Children.toArray(children);
  const count = items.length;
  return (
    <div className={variant === "tiles" ? TILE_GRID : PANEL_GRID}>
      {items.map((item, index) => (
        <div
          key={isValidElement(item) && item.key !== null ? item.key : index}
          className={cn("flex min-w-0 flex-col", cellClass(variant, index, count))}
        >
          {item}
        </div>
      ))}
    </div>
  );
}
