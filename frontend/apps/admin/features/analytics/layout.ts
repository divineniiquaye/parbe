/*
 * Layout rules for the analytics page (design-tokens.md §8.8 "Analytics layout", AN-01). Plain class
 * strings with no JSX, so `layout.test.ts` can read them with node --test. Breakpoints: 360px is the
 * smallest width, md is 768px, xl is 1280px. Tokens only (design-tokens.md §3): no hex, no shadows.
 */

export const TILE_GRID = "grid grid-cols-2 gap-4 md:grid-cols-3 xl:grid-cols-6";

export const TILE_SPAN_TWO = "xl:col-span-2";

export const PANEL_STACK = "flex min-w-0 flex-col gap-6";

export const REPORT_BLOCK = "flex min-w-0 flex-col gap-3";

export const REPORT_GRID =
  "grid grid-cols-[minmax(0,1fr)] gap-6 md:grid-cols-[repeat(2,minmax(0,1fr))] xl:grid-cols-[repeat(3,minmax(0,1fr))]";

export const TRAFFIC_FEATURE_GRID =
  "grid min-w-0 grid-cols-1 gap-6 xl:grid-cols-[minmax(0,1.65fr)_minmax(18rem,1fr)]";

export const LONG_TEXT = "min-w-0 [overflow-wrap:anywhere]";

export const REPORT_REGION =
  "w-full min-w-0 overflow-x-auto rounded-card-sm border border-mortar bg-paper focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay";

export const REPORT_TABLE =
  "w-full min-w-full table-auto border-collapse font-sans text-body-sm text-ink";

export const REPORT_TABLE_STACKED =
  "max-md:block max-md:[&_thead]:sr-only max-md:[&_tbody]:block max-md:[&_tbody_tr]:grid max-md:[&_tbody_tr]:w-full max-md:[&_tbody_tr]:grid-cols-2 max-md:[&_tbody_tr]:gap-x-5 max-md:[&_tbody_tr]:gap-y-3 max-md:[&_tbody_tr]:px-4 max-md:[&_tbody_tr]:py-4 max-md:[&_tbody_td]:grid max-md:[&_tbody_td]:grid-cols-1 max-md:[&_tbody_td]:gap-y-1 max-md:[&_tbody_td]:px-2 max-md:[&_tbody_td]:h-auto max-md:[&_tbody_td]:py-1 max-md:[&_tbody_td:first-child]:col-span-2 max-md:[&_tbody_td>span]:block";

export const REPORT_ROW = "border-b border-mortar last:border-b-0 md:hover:bg-mist";

export const REPORT_HEADER_CELL =
  "h-10 whitespace-nowrap border-b border-mortar bg-mist px-3 text-left align-middle font-mono text-caption font-normal uppercase text-slate sm:px-4";

export const REPORT_CELL = "h-[52px] px-3 py-2 text-left align-middle sm:px-4";

export const REPORT_CAPTION = "hidden font-mono text-caption uppercase text-slate";

export const REPORT_NUMBER = "whitespace-nowrap text-right font-mono tabular-nums md:w-[1%]";

export const REPORT_NAME = "md:w-full";

export const ANALYTICS_TAB_WRAP = "mb-6 min-w-0 max-w-full";

export const ANALYTICS_TAB_BAR = "w-full max-w-full overflow-x-auto sm:w-auto";
