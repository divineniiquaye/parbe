import assert from "node:assert/strict";
import { test } from "node:test";

import {
  agendaDays,
  barPlacement,
  barStyleOf,
  type CalendarEntry,
  calendarHref,
  filterBySource,
  monthGroups,
  monthWeeks,
  nightStates,
  pickRange,
  rangeIsFree,
  toBars,
  turnoverDates,
  windowDates,
} from "./layout.ts";

const LISTING = "3f2a9c1e-1111-4a2b-8c3d-0123456789ab";

function reservation(
  start: string,
  end: string,
  extra: Partial<CalendarEntry> = {},
): CalendarEntry {
  return {
    type: "reservation",
    id: `r-${start}`,
    listingId: LISTING,
    channel: "direct",
    source: "manual",
    status: "confirmed",
    label: "Jordan Lee",
    start,
    end,
    bookingRef: null,
    holdExpiresAt: null,
    ...extra,
  };
}

function block(start: string, end: string): CalendarEntry {
  return {
    type: "block",
    id: `b-${start}`,
    listingId: LISTING,
    channel: "direct",
    source: "manual",
    status: null,
    label: "Owner stay",
    start,
    end,
    bookingRef: null,
    holdExpiresAt: null,
  };
}

test("a window lists every day in [from, to)", () => {
  assert.deepEqual(windowDates("2026-12-01", "2026-12-04"), [
    "2026-12-01",
    "2026-12-02",
    "2026-12-03",
  ]);
  assert.deepEqual(windowDates("2026-12-01", "2026-12-01"), []);
});

test("bars run midpoint to midpoint so a turnover shares the day", () => {
  const leaving = reservation("2026-12-01", "2026-12-04");
  const arriving = reservation("2026-12-04", "2026-12-06");
  const out = barPlacement(leaving, "2026-12-01", "2026-12-08");
  const into = barPlacement(arriving, "2026-12-01", "2026-12-08");

  assert.deepEqual(out, { left: (0.5 / 7) * 100, right: (3.5 / 7) * 100 });
  assert.equal(out.right, into.left, "the leaving bar ends exactly where the arriving bar starts");
});

test("a bar starting before the window or ending after it is clamped to the edge", () => {
  const long = reservation("2026-11-20", "2026-12-10");
  assert.deepEqual(barPlacement(long, "2026-12-01", "2026-12-06"), { left: 0, right: 100 });
  const one = reservation("2026-12-02", "2026-12-03");
  assert.deepEqual(barPlacement(one, "2026-12-01", "2026-12-06"), {
    left: (1.5 / 5) * 100,
    right: (2.5 / 5) * 100,
  });
  assert.deepEqual(barPlacement(one, "2026-12-02", "2026-12-02"), { left: 0, right: 0 });
});

test("turnover dates are the nights one stay leaves and another arrives", () => {
  assert.deepEqual(
    turnoverDates([
      reservation("2026-12-01", "2026-12-04"),
      reservation("2026-12-04", "2026-12-06"),
      reservation("2026-12-08", "2026-12-10"),
      block("2026-12-06", "2026-12-07"),
    ]),
    ["2026-12-04"],
    "a block edge is not a turnover",
  );
});

test("bar styles follow status first, then the source", () => {
  assert.equal(barStyleOf(reservation("2026-12-01", "2026-12-02")), "confirmed");
  assert.equal(
    barStyleOf(reservation("2026-12-01", "2026-12-02", { status: "checked_in" })),
    "confirmed",
  );
  assert.equal(
    barStyleOf(reservation("2026-12-01", "2026-12-02", { status: "checked_out" })),
    "checked_out",
  );
  assert.equal(
    barStyleOf(reservation("2026-12-01", "2026-12-02", { status: "tentative" })),
    "tentative",
  );
  assert.equal(
    barStyleOf(reservation("2026-12-01", "2026-12-02", { status: "tentative", source: "website" })),
    "request",
  );
  assert.equal(
    barStyleOf(reservation("2026-12-01", "2026-12-02", { status: "tentative", source: "ical" })),
    "tentative",
  );
  assert.equal(barStyleOf(block("2026-12-01", "2026-12-02")), "block");
});

test("night states prefer booked over blocked over free", () => {
  const states = nightStates(
    [reservation("2026-12-02", "2026-12-04"), block("2026-12-03", "2026-12-05")],
    "2026-12-01",
    "2026-12-06",
  );
  assert.equal(states.get("2026-12-01"), "free");
  assert.equal(states.get("2026-12-02"), "booked");
  assert.equal(states.get("2026-12-03"), "booked");
  assert.equal(states.get("2026-12-04"), "blocked");
  assert.equal(states.get("2026-12-05"), "free", "the block's end is not a blocked night");
  assert.equal(states.get("2026-12-06"), undefined, "the window is half-open");
});

test("picking free cells selects the cells as nights, in either direction", () => {
  assert.deepEqual(pickRange(null, "2026-12-02"), { anchor: "2026-12-02", range: null });
  assert.deepEqual(pickRange("2026-12-02", "2026-12-05"), {
    anchor: null,
    range: { from: "2026-12-02", to: "2026-12-06" },
  });
  assert.deepEqual(pickRange("2026-12-05", "2026-12-02"), {
    anchor: null,
    range: { from: "2026-12-02", to: "2026-12-06" },
  });
  assert.deepEqual(
    pickRange("2026-12-02", "2026-12-02"),
    {
      anchor: null,
      range: { from: "2026-12-02", to: "2026-12-03" },
    },
    "a second press on the same day books one night",
  );
});

test("a range is free only when every night is free", () => {
  const states = nightStates([reservation("2026-12-03", "2026-12-04")], "2026-12-01", "2026-12-06");
  const isFree = (date: string) => states.get(date) === "free";
  assert.equal(rangeIsFree("2026-12-01", "2026-12-03", isFree), true);
  assert.equal(rangeIsFree("2026-12-01", "2026-12-04", isFree), false);
  assert.equal(
    rangeIsFree("2026-12-05", "2026-12-05", isFree),
    false,
    "an empty range is not free",
  );
});

test("the source filter keeps only the chosen sources and never colours the data", () => {
  const entries = [
    reservation("2026-12-01", "2026-12-02", { source: "manual" }),
    reservation("2026-12-02", "2026-12-03", { source: "ical" }),
    reservation("2026-12-03", "2026-12-04", { source: "website" }),
  ];
  assert.equal(filterBySource(entries, []).length, 3);
  assert.deepEqual(
    filterBySource(entries, ["ical", "website"]).map((entry) => entry.source),
    ["ical", "website"],
  );
});

test("the month grid starts on the Monday on or before the 1st and marks weekends", () => {
  const weeks = monthWeeks("2026-12-01", [reservation("2026-12-26", "2026-12-29")], "p1");
  assert.equal(weeks.length, 6);
  assert.equal(weeks[0]?.weekStart, "2026-11-30");
  assert.equal(weeks[0]?.days[0]?.date, "2026-11-30");
  assert.equal(weeks[0]?.days[0]?.inMonth, false);
  const dec26 = weeks[3]?.days.find((day) => day.date === "2026-12-26");
  assert.equal(dec26?.state, "booked");
  assert.equal(dec26?.entries.length, 1);
  const sat = weeks[0]?.days.find((day) => day.date === "2026-12-05");
  assert.equal(sat?.weekend, true);
});

test("a month bar that crosses weeks is clipped to the week it is drawn in", () => {
  const weeks = monthWeeks("2026-12-01", [reservation("2026-12-04", "2026-12-09")], "p1");
  const firstWeek = weeks.find((week) => week.weekStart === "2026-11-30");
  const secondWeek = weeks.find((week) => week.weekStart === "2026-12-07");
  assert.equal(firstWeek?.bars.length, 1);
  assert.equal(firstWeek?.bars[0]?.right, 7, "the first week draws to its right edge");
  assert.equal(secondWeek?.bars[0]?.left, 0, "the next week starts at its left edge");
  assert.equal(secondWeek?.bars[0]?.right, 2.5);
});

test("the agenda lists only the month's days that have entries", () => {
  const days = agendaDays(
    "2026-12-01",
    [
      reservation("2026-11-30", "2026-12-02"),
      reservation("2026-12-30", "2027-01-02"),
      block("2026-12-10", "2026-12-11"),
    ],
    "p1",
  );
  assert.deepEqual(
    days.map((day) => day.date),
    ["2026-12-01", "2026-12-10", "2026-12-30", "2026-12-31"],
  );
  assert.equal(days[0]?.entries[0]?.propertyId, "p1");
});

test("the timeline header groups consecutive days by month", () => {
  assert.deepEqual(monthGroups(["2026-11-30", "2026-12-01", "2026-12-02", "2027-01-01"]), [
    { label: "November 2026", start: 0, span: 1 },
    { label: "December 2026", start: 1, span: 2 },
    { label: "January 2027", start: 3, span: 1 },
  ]);
});

test("bars keep the entries in date order with their nights counted", () => {
  const bars = toBars(
    [reservation("2026-12-04", "2026-12-06"), reservation("2026-12-01", "2026-12-03")],
    "p1",
  );
  assert.deepEqual(
    bars.map((bar) => bar.start),
    ["2026-12-01", "2026-12-04"],
  );
  assert.equal(bars[0]?.nights, 2);
  assert.equal(bars[0]?.propertyId, "p1");
});

test("the calendar URL carries the view, window, month, properties and sources", () => {
  const href = calendarHref({
    view: "timeline",
    from: "2026-12-01",
    to: "2026-12-15",
    month: "2026-12-18",
    propertyIds: ["p1", "p2"],
    sources: ["ical", "website"],
  });
  assert.equal(
    href,
    "/calendar?view=timeline&from=2026-12-01&to=2026-12-15&month=2026-12-01&property=p1&property=p2&source=ical&source=website",
  );
  assert.equal(
    calendarHref({ view: null, from: "", to: "", month: "", propertyIds: [], sources: [] }),
    "/calendar?",
  );
});
