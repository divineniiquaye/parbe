import assert from "node:assert/strict";
import { test } from "node:test";

import { footer, nav } from "./content.ts";

/*
 * The owner retired /corporate (2026-12-01): the page, its header pill item, the grouped-menu item,
 * the footer link and the sitemap entry are gone. This pins the menu and footer so a later edit does
 * not quietly bring the dead link back.
 */

function hrefs(): string[] {
  const out: string[] = [];
  for (const link of nav.pill) out.push(link.href);
  for (const link of nav.more.links) out.push(link.href);
  for (const group of nav.groups) for (const link of group.links) out.push(link.href);
  for (const column of footer.columns) for (const link of column.links) out.push(link.href);
  return out;
}

test("no header or footer link points at the retired corporate page", () => {
  const links = hrefs();
  assert.ok(links.length > 0);
  assert.equal(
    links.filter((href) => href === "/corporate").length,
    0,
    "the corporate link is gone from every menu and the footer",
  );
});

test("the experiences page stays in the header and footer", () => {
  assert.ok(nav.pill.some((link) => link.href === "/experiences"));
  assert.ok(nav.groups.some((group) => group.links.some((link) => link.href === "/experiences")));
  assert.ok(
    footer.columns.some((column) => column.links.some((link) => link.href === "/experiences")),
  );
});
