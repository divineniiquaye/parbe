import assert from "node:assert/strict";
import { test } from "node:test";

import {
  addDays,
  canCheckIn,
  dateToIso,
  firstUnavailableNight,
  formatDisplayDate,
  formatShortDate,
  isIsoDate,
  isoToDate,
  makeDayBlocked,
  nightsBetween,
  pickRangeDay,
  type RangeDraft,
  rangeError,
  rangeErrorMessage,
  type RangeRules,
} from "./date-range.ts";

const EMPTY: RangeDraft = { from: null, to: null };

function rules(overrides: Partial<RangeRules> = {}): RangeRules {
  const booked = new Set(["2026-12-14"]);
  return {
    min: "2026-12-01",
    max: "2026-12-31",
    minNights: 2,
    isDateDisabled: (iso) => booked.has(iso),
    ...overrides,
  };
}

function withTimeZone(zone: string, fn: () => void): void {
  const previous = process.env.TZ;
  process.env.TZ = zone;
  try {
    fn();
  } finally {
    if (previous === undefined) delete process.env.TZ;
    else process.env.TZ = previous;
  }
}

test("isIsoDate accepts only real calendar days in YYYY-MM-DD form", () => {
  assert.equal(isIsoDate("2026-02-28"), true);
  assert.equal(isIsoDate("2024-02-29"), true);
  assert.equal(isIsoDate("2026-02-29"), false, "2026 is not a leap year");
  assert.equal(isIsoDate("2026-02-30"), false);
  assert.equal(isIsoDate("2026-13-01"), false);
  assert.equal(isIsoDate("2026-1-01"), false);
  assert.equal(isIsoDate("12/12/2026"), false);
  assert.equal(isIsoDate(20261212), false);
});

test("ISO days round-trip through local noon across the London DST changes", () => {
  withTimeZone("Europe/London", () => {
    for (const start of ["2026-03-25", "2026-10-22"]) {
      for (let step = 0; step < 8; step += 1) {
        const iso = addDays(start, step);
        const date = isoToDate(iso);
        assert.equal(date.getHours(), 12, `${iso} must be noon local`);
        assert.equal(dateToIso(date), iso);
      }
    }
  });
});

test("night counts and day arithmetic ignore DST", () => {
  withTimeZone("Europe/London", () => {
    // The clocks go forward on 2026-03-29: a 23-hour day, still one calendar day.
    assert.equal(nightsBetween("2026-03-28", "2026-03-30"), 2);
    assert.equal(addDays("2026-03-28", 2), "2026-03-30");
    // And back on 2026-10-25.
    assert.equal(nightsBetween("2026-10-24", "2026-10-26"), 2);
    assert.equal(addDays("2026-10-25", 1), "2026-10-26");
  });
});

test("a pending check-in closes on a later free day within the length rules", () => {
  const r = pickRangeDay({ from: "2026-12-10", to: null }, "2026-12-13", rules());
  assert.deepEqual(r.draft, { from: "2026-12-10", to: "2026-12-13" });
  assert.equal(r.error, null);
});

test("a check-out one night after check-in is refused with too-short", () => {
  const draft: RangeDraft = { from: "2026-12-10", to: null };
  const r = pickRangeDay(draft, "2026-12-11", rules({ minNights: 2 }));
  assert.equal(r.error, "too-short");
  assert.deepEqual(r.draft, draft, "the previous selection is kept");
});

test("a day on or before the check-in restarts the stay there", () => {
  const earlier = pickRangeDay({ from: "2026-12-10", to: null }, "2026-12-08", rules());
  assert.deepEqual(earlier.draft, { from: "2026-12-08", to: null });
  const same = pickRangeDay({ from: "2026-12-10", to: null }, "2026-12-10", rules());
  assert.deepEqual(same.draft, { from: "2026-12-10", to: null });
});

test("a click on a complete stay starts a new one", () => {
  const r = pickRangeDay({ from: "2026-12-03", to: "2026-12-06" }, "2026-12-20", rules());
  assert.deepEqual(r.draft, { from: "2026-12-20", to: null });
});

test("a stay may not contain a disabled night, but may end on the first one", () => {
  // Nights 10, 11, 12, 13 are free; 14 is booked.
  assert.equal(
    rangeError("2026-12-10", "2026-12-14", rules()),
    null,
    "check-out on the booked day",
  );
  assert.equal(
    rangeError("2026-12-10", "2026-12-15", rules()),
    "unavailable",
    "night 14 is inside",
  );
  assert.equal(rangeError("2026-12-13", "2026-12-16", rules()), "unavailable");
});

test("a booked day cannot open a stay", () => {
  const r = pickRangeDay(EMPTY, "2026-12-14", rules());
  assert.equal(r.error, "unavailable");
  assert.deepEqual(r.draft, EMPTY);
  assert.equal(canCheckIn("2026-12-14", rules()), false);
});

test("days outside the bookable window are out-of-bounds", () => {
  const r = pickRangeDay(EMPTY, "2027-01-02", rules());
  assert.equal(r.error, "out-of-bounds");
  assert.equal(rangeError("2026-12-30", "2027-01-02", rules()), "out-of-bounds");
});

test("minimum and maximum nights are enforced", () => {
  const limited = rules({ minNights: 2, maxNights: 5 });
  assert.equal(rangeError("2026-12-01", "2026-12-02", limited), "too-short");
  assert.equal(rangeError("2026-12-01", "2026-12-03", limited), null);
  assert.equal(rangeError("2026-12-01", "2026-12-06", limited), null, "exactly five nights");
  assert.equal(rangeError("2026-12-01", "2026-12-07", limited), "too-long", "six nights");
});

test("day blocking clamps the pending range at the first booked night", () => {
  const blocked = makeDayBlocked({ from: "2026-12-10", to: null }, rules());
  assert.equal(blocked("2026-12-08"), false, "an earlier day restarts the stay");
  assert.equal(blocked("2026-12-10"), false, "the check-in day itself");
  assert.equal(blocked("2026-12-13"), false, "a free night's check-out");
  assert.equal(blocked("2026-12-14"), false, "check-out may fall on the first booked night");
  assert.equal(blocked("2026-12-15"), true, "every day after the booked night is blocked");
  assert.equal(blocked("2027-01-02"), true, "outside the bookable window");
});

test("day blocking respects the maximum stay while a check-in is pending", () => {
  const blocked = makeDayBlocked({ from: "2026-12-01", to: null }, rules({ maxNights: 3 }));
  assert.equal(blocked("2026-12-04"), false, "three nights");
  assert.equal(blocked("2026-12-05"), true, "four nights is over the limit");
});

test("a complete stay blocks booked days as check-in", () => {
  const blocked = makeDayBlocked({ from: "2026-12-02", to: "2026-12-05" }, rules());
  assert.equal(blocked("2026-12-14"), true);
  assert.equal(blocked("2026-12-20"), false);
});

test("the first unavailable night is found from the check-in day", () => {
  assert.equal(firstUnavailableNight("2026-12-10", rules()), "2026-12-14");
  assert.equal(firstUnavailableNight("2026-12-15", rules()), null);
  assert.equal(firstUnavailableNight("2026-12-10", {}), null, "no unavailable nights configured");
});

test("refused picks name the rule that failed", () => {
  assert.equal(rangeErrorMessage("too-short", rules({ minNights: 2 })), "Minimum 2 nights");
  assert.equal(rangeErrorMessage("too-short", rules({ minNights: 1 })), "Minimum 1 night");
  assert.equal(rangeErrorMessage("too-long", rules({ maxNights: 5 })), "Maximum 5 nights");
  assert.equal(rangeErrorMessage("unavailable", rules()), "Includes an unavailable night");
});

test("display dates read in en-GB and never shift with the viewer's zone", () => {
  // 2026-12-12 is a Saturday.
  assert.equal(formatDisplayDate("2026-12-12"), "Sat 12 Dec 2026");
  assert.equal(formatShortDate("2026-12-12"), "Sat 12 Dec");
  withTimeZone("Pacific/Kiritimati", () => {
    assert.equal(formatDisplayDate("2026-12-12"), "Sat 12 Dec 2026");
  });
});
