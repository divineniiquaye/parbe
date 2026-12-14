import assert from "node:assert/strict";
import { test } from "node:test";

import {
  addAnalyticsAmounts,
  addAnalyticsDays,
  ANALYTICS_MAX_DAYS,
  ANALYTICS_RANGE_FALLBACK,
  analyticsCurrencyTotals,
  analyticsDefaultRange,
  analyticsPresetRange,
  analyticsPresetValues,
  analyticsRangeDays,
  analyticsRangeInput,
  formatAnalyticsAmount,
  formatAnalyticsAmounts,
  isAnalyticsDay,
  parseAnalyticsRange,
} from "./analytics.ts";

/*
 * Negative first: the range the admin puts in the URL is the range the API accepts — a real
 * half-open window of 1..400 days — and money is formatted per currency, never added across
 * currencies (api.md §28, design-tokens.md §8.8). The API checks the same rules again.
 */

const TODAY = "2026-12-02";

function plain(text: string): string {
  return text.replace(/\u00a0/g, " ");
}

test("a range of zero days is refused", () => {
  for (const date of [TODAY, "2026-01-01"]) {
    const result = analyticsRangeInput.safeParse({ from: date, to: date });
    assert.equal(result.success, false, date);
    if (!result.success) {
      assert.deepEqual(result.error.issues[0]?.path, ["to"]);
      assert.equal(result.error.issues[0]?.message, "The end date must be after the start date.");
    }
  }
});

test("a range longer than 400 days is refused, and exactly 400 is accepted", () => {
  assert.equal(analyticsRangeDays({ from: "2025-01-01", to: "2026-02-05" }), 400);
  assert.equal(
    analyticsRangeInput.safeParse({ from: "2025-01-01", to: "2026-02-05" }).success,
    true,
  );

  const tooLong = { from: "2025-01-01", to: "2026-02-06" };
  assert.equal(analyticsRangeDays(tooLong), ANALYTICS_MAX_DAYS + 1);
  const result = analyticsRangeInput.safeParse(tooLong);
  assert.equal(result.success, false);
  if (!result.success) {
    assert.deepEqual(result.error.issues[0]?.path, ["to"]);
    assert.equal(result.error.issues[0]?.message, "Choose at most 400 days.");
  }
});

test("a range that ends before it starts is refused", () => {
  const result = analyticsRangeInput.safeParse({ from: "2026-12-03", to: "2026-12-02" });
  assert.equal(result.success, false);
  if (!result.success) assert.deepEqual(result.error.issues[0]?.path, ["to"]);
});

test("malformed and impossible dates are refused", () => {
  for (const value of ["", "2026-2-3", "02-12-2026", "2026-02-31", "2026-13-01", "not-a-date"]) {
    const result = analyticsRangeInput.safeParse({ from: value, to: "2026-12-03" });
    assert.equal(result.success, false, value);
  }
  for (const value of ["", "2026-02-30", "2026-00-10", "2026-1-01"]) {
    const result = analyticsRangeInput.safeParse({ from: "2026-12-02", to: value });
    assert.equal(result.success, false, value);
  }
  assert.equal(isAnalyticsDay("2026-02-29"), false, "2026 is not a leap year");
  assert.equal(isAnalyticsDay("2028-02-29"), true);
  assert.equal(isAnalyticsDay("2026-12-02"), true);
});

test("every documented preset is a valid range inside the limit", () => {
  assert.deepEqual(analyticsPresetValues, ["last7", "last30", "last90", "thisYear"]);
  for (const preset of analyticsPresetValues) {
    const range = analyticsPresetRange(preset, TODAY);
    assert.equal(analyticsRangeInput.safeParse(range).success, true, preset);
    assert.ok(analyticsRangeDays(range) >= 1, preset);
    assert.ok(analyticsRangeDays(range) <= ANALYTICS_MAX_DAYS, preset);
    assert.equal(range.to, "2026-12-03", `${preset} ends after today`);
  }
  assert.deepEqual(analyticsPresetRange("last7", TODAY), {
    from: "2026-11-26",
    to: "2026-12-03",
  });
  assert.equal(analyticsRangeDays(analyticsPresetRange("last90", TODAY)), 90);
  assert.equal(analyticsPresetRange("thisYear", TODAY).from, "2026-01-01");
  assert.deepEqual(analyticsDefaultRange(TODAY), {
    from: "2026-11-03",
    to: "2026-12-03",
  });
  assert.equal(addAnalyticsDays(TODAY, 1), "2026-12-03");
});

test("the URL range falls back to the last 30 days with a sentence, never an error", () => {
  assert.deepEqual(parseAnalyticsRange({}, TODAY), {
    range: analyticsDefaultRange(TODAY),
    problem: null,
  });
  assert.deepEqual(parseAnalyticsRange({ from: "2026-11-01", to: "2026-12-01" }, TODAY), {
    range: { from: "2026-11-01", to: "2026-12-01" },
    problem: null,
  });

  for (const raw of [
    { from: "2026-12-02" },
    { to: "2026-12-02" },
    { from: "2026-12-02", to: "2026-12-02" },
    { from: "2024-01-01", to: "2026-12-02" },
    { from: "2026-02-31", to: "2026-03-02" },
    { from: ["2026-12-02"], to: "bad" },
  ]) {
    assert.deepEqual(
      parseAnalyticsRange(raw, TODAY),
      { range: analyticsDefaultRange(TODAY), problem: ANALYTICS_RANGE_FALLBACK },
      JSON.stringify(raw),
    );
  }
});

test("amounts of one currency add up, different currencies never do", () => {
  const mixed = [
    { currency: "GHS", amountMinor: 100 },
    { currency: "USD", amountMinor: 200 },
    { currency: "GHS", amountMinor: 50 },
  ];
  assert.deepEqual(analyticsCurrencyTotals(mixed), [
    { currency: "GHS", amountMinor: 150 },
    { currency: "USD", amountMinor: 200 },
  ]);

  const text = formatAnalyticsAmounts(mixed);
  assert.equal(text, `${formatAnalyticsAmount(150, "GHS")} · ${formatAnalyticsAmount(200, "USD")}`);
  assert.equal(text.split(" · ").length, 2, "one segment per currency");
  assert.ok(!text.includes(formatAnalyticsAmount(350, "GHS")), "no cross-currency total");
  assert.ok(!text.includes("3.50"), "no cross-currency total in any shape");

  assert.equal(plain(formatAnalyticsAmount(123456, "GHS")), "GHS 1,234.56");
  assert.equal(formatAnalyticsAmount(200, "USD"), "$2.00");
  assert.equal(formatAnalyticsAmounts([]), "");
  assert.deepEqual(analyticsCurrencyTotals([]), []);
});

test("a currency keeps its own digits", () => {
  assert.equal(formatAnalyticsAmount(100, "JPY"), "¥100");
  assert.equal(plain(formatAnalyticsAmount(100, "KWD")), "KWD 0.100");
  assert.equal(plain(formatAnalyticsAmount(0, "GHS")), "GHS 0.00");
});

test("addAnalyticsAmounts adds one currency and refuses to add two", () => {
  assert.deepEqual(
    addAnalyticsAmounts([
      { currency: "GHS", amountMinor: 1200 },
      { currency: "GHS", amountMinor: 300 },
    ]),
    { currency: "GHS", amountMinor: 1500 },
  );
  assert.throws(
    () =>
      addAnalyticsAmounts([
        { currency: "GHS", amountMinor: 1200 },
        { currency: "USD", amountMinor: 300 },
      ]),
    RangeError,
    "amounts of different currencies are never summed",
  );
  assert.throws(() => addAnalyticsAmounts([]), RangeError, "an empty sum has no currency");
});
