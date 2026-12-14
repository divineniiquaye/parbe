import assert from "node:assert/strict";
import { test } from "node:test";

import {
  ANALYTICS_TAB_BAR,
  ANALYTICS_TAB_WRAP,
  LONG_TEXT,
  PANEL_STACK,
  REPORT_CELL,
  REPORT_HEADER_CELL,
  REPORT_REGION,
  REPORT_ROW,
  REPORT_TABLE,
  REPORT_TABLE_STACKED,
  TILE_GRID,
  TILE_SPAN_TWO,
} from "./layout.ts";

/*
 * Negative first (AN-01/AN-03): the layout rules are class strings, so these tests read them. They
 * prove the rules are written (2 tiles at 360px, compact tables on one surface, a long name wraps,
 * the tab bar scrolls inside itself). Browser measurements at 360, 768 and 1440px are recorded in
 * the PR body, because node has no layout engine.
 */

const tokens = (value: string): Set<string> => new Set(value.split(/\s+/).filter(Boolean));

test("stat tiles are 2 columns from 360px, 3 from md and 6 from xl, never one column", () => {
  const tokensOf = tokens(TILE_GRID);
  assert.ok(tokensOf.has("grid-cols-2"), "two columns at the smallest width");
  assert.ok(tokensOf.has("md:grid-cols-3"), "three columns from md (768px)");
  assert.ok(tokensOf.has("xl:grid-cols-6"), "six columns from xl (1280px)");
  for (const token of tokensOf) {
    assert.ok(!/^grid-cols-(1|\[)/.test(token), `no single-column base rule (${token})`);
  }
});

test("a three-tile report spans two of the six xl columns per tile, so the row fills", () => {
  assert.ok(tokens(TILE_SPAN_TWO).has("xl:col-span-2"));
});

test("report tables stay on one paper surface with compact divided rows at every width", () => {
  const table = tokens(REPORT_TABLE);
  assert.ok(table.has("table-auto"), "the table keeps native column layout");
  assert.ok(table.has("min-w-full"), "the table fills its report surface");
  assert.ok(![...table].some((token) => token.startsWith("max-md:")));
  const row = tokens(REPORT_ROW);
  assert.ok(row.has("border-b"), "thin dividers separate report records");
  assert.ok(
    ![...row].some((token) => /^(min-)?h-/.test(token)),
    "a table row ignores min-height, so the row height is set on its cells",
  );
  assert.ok(tokens(REPORT_CELL).has("h-[52px]"), "table rows are 52px (design-tokens.md §7.1)");
  for (const token of ["mb-4", "rounded-card-sm", "bg-paper", "max-md:flex", "max-md:p-5"]) {
    assert.ok(!row.has(token), `rows are not independent cards (${token})`);
  }
  const header = tokens(REPORT_HEADER_CELL);
  assert.ok(header.has("bg-mist"), "the shared header band names each column");
  assert.ok(header.has("whitespace-nowrap"), "column names stay readable while the table scrolls");
  assert.ok(
    header.has("border-b") && header.has("border-mortar"),
    "a rule separates the header from the first row, though the header row drops its own",
  );
  const stacked = tokens(REPORT_TABLE_STACKED);
  assert.ok(stacked.has("max-md:block"), "dense tables use a phone layout below md");
  assert.ok(
    stacked.has("max-md:[&_thead]:sr-only"),
    "the native header stays available to assistive tech",
  );
  assert.ok(
    stacked.has("max-md:[&_tbody_tr]:grid-cols-2"),
    "dense rows organize metrics in two columns",
  );
  assert.ok(
    stacked.has("max-md:[&_tbody_td>span]:block"),
    "dense mobile rows show their field names",
  );
  assert.ok(
    stacked.has("max-md:[&_tbody_td]:h-auto"),
    "stacked cells drop the table row height so each labelled line is as tall as its content",
  );
  const region = tokens(REPORT_REGION);
  assert.ok(region.has("bg-paper"), "the report itself owns the paper surface");
  assert.ok(region.has("border") && region.has("border-mortar"));
  const everything = [REPORT_TABLE, REPORT_ROW, REPORT_CELL, REPORT_HEADER_CELL].join(" ");
  assert.ok(!/(^|\s)max-xl:/.test(everything), "no rule waits for xl: tables are tables at md");
  assert.ok(!/(^|\s)xl:block(\s|$)/.test(everything));
});

test("a table scrolls inside its own region and never widens the page", () => {
  const region = tokens(REPORT_REGION);
  assert.ok(region.has("w-full"));
  assert.ok(region.has("min-w-0"), "a grid or flex parent may shrink it");
  assert.ok(region.has("overflow-x-auto"), "a wide table scrolls in its own box");
  assert.ok(region.has("focus-visible:outline-clay"), "the scroll region has a visible focus ring");
});

test("a long home name, path or referrer wraps instead of forcing the table wider", () => {
  const text = tokens(LONG_TEXT);
  assert.ok(text.has("[overflow-wrap:anywhere]"), "a 90-character word with no spaces still wraps");
  assert.ok(
    !text.has("break-words"),
    "break-words would set overflow-wrap too and win, so it is not combined",
  );
  assert.ok(tokens(PANEL_STACK).has("min-w-0"), "panels may shrink inside the page");
});

test("the tab bar is a scroll box inside the page, not a row that widens it", () => {
  const wrap = tokens(ANALYTICS_TAB_WRAP);
  assert.ok(wrap.has("min-w-0"));
  assert.ok(wrap.has("max-w-full"));
  const bar = tokens(ANALYTICS_TAB_BAR);
  assert.ok(bar.has("max-w-full"));
  assert.ok(bar.has("overflow-x-auto"), "four tabs scroll inside the bar at 360px");
  assert.ok(bar.has("w-full"));
});
