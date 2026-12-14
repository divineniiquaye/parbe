import assert from "node:assert/strict";
import { test } from "node:test";

import {
  ANALYTICS_TAB_LABELS,
  ANALYTICS_TABS,
  analyticsHref,
  legacyPaymentsHref,
  parseAnalyticsTab,
} from "./range.ts";

/*
 * Negative first (FN-02): the Payments tab is gone. `?tab=payments` opens Finance, and the old URL
 * redirects to the canonical `?tab=finance` with the same dates (api.md §34, design-tokens.md §8.8).
 */

test("the four tabs are Traffic, Homes, Finance and Bookings; no Payments tab remains", () => {
  assert.deepEqual([...ANALYTICS_TABS], ["traffic", "homes", "finance", "bookings"]);
  assert.ok(!(ANALYTICS_TABS as readonly string[]).includes("payments"));
  assert.equal(ANALYTICS_TAB_LABELS.finance, "Finance");
  assert.ok(!Object.values(ANALYTICS_TAB_LABELS).includes("Payments"));
});

test("?tab=payments opens Finance, and an unknown tab falls back to Traffic", () => {
  assert.equal(parseAnalyticsTab("payments"), "finance");
  assert.equal(parseAnalyticsTab(["payments", "traffic"]), "finance");
  assert.equal(parseAnalyticsTab("finance"), "finance");
  assert.equal(parseAnalyticsTab("nonsense"), "traffic");
  assert.equal(parseAnalyticsTab(undefined), "traffic");
});

test("a finance link keeps the chosen dates in the URL", () => {
  assert.equal(
    analyticsHref("finance", { from: "2026-11-01", to: "2026-12-01" }),
    "/analytics?tab=finance&from=2026-11-01&to=2026-12-01",
  );
  assert.equal(analyticsHref("finance", null), "/analytics?tab=finance");
});

test("the old payments URL redirects to finance with the same dates, and other URLs do not", () => {
  assert.equal(
    legacyPaymentsHref({ tab: "payments", from: "2026-11-01", to: "2026-12-01" }),
    "/analytics?tab=finance&from=2026-11-01&to=2026-12-01",
  );
  assert.equal(legacyPaymentsHref({ tab: ["payments"] }), "/analytics?tab=finance");
  assert.equal(legacyPaymentsHref({ tab: "finance", from: "2026-11-01" }), null);
  assert.equal(legacyPaymentsHref({ tab: "traffic" }), null);
  assert.equal(legacyPaymentsHref({}), null);
});
