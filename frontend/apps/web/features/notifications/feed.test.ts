import assert from "node:assert/strict";
import { test } from "node:test";

import {
  announcement,
  applyRead,
  applyReadAll,
  bellBadge,
  mergePage,
  safeLinkPath,
  unreadWords,
} from "./feed.ts";

/*
 * The bell and the page read the same rows (design-tokens.md §9.3, §9.5). The negative cases come
 * first: a count of zero shows no pill, a read names only the rows it was given, and a row link that
 * is not a path inside this site is never followed.
 */

const T1 = "2026-12-01T10:00:00.000Z";
const NOW = "2026-12-03T10:00:00.000Z";

test("zero unread shows no pill, and the words follow the count", () => {
  assert.equal(bellBadge(0), null);
  assert.equal(bellBadge(-1), null);
  assert.deepEqual(bellBadge(1), { label: "1", srText: "1 unread notification" });
  assert.deepEqual(bellBadge(9), { label: "9", srText: "9 unread notifications" });
  assert.deepEqual(bellBadge(10), { label: "9+", srText: "10 unread notifications" });
  assert.equal(unreadWords(0), "0 unread notifications");
});

test("the count is announced only when it rises after the first load", () => {
  assert.equal(announcement(null, 3), null, "no announcement on the first load");
  assert.equal(announcement(3, 3), null, "a count that stays put is silent");
  assert.equal(announcement(3, 1), null, "a count that falls is silent");
  assert.equal(announcement(1, 2), "You have 2 unread notifications.");
});

test("marking named rows read changes only those unread rows", () => {
  const rows = [
    { id: "a", readAt: null },
    { id: "b", readAt: null },
    { id: "c", readAt: T1 },
  ];
  const next = applyRead(rows, ["a", "c", "missing"], NOW);
  assert.equal(next[0]?.readAt, NOW);
  assert.equal(next[1], rows[1], "an unnamed row keeps its reference");
  assert.equal(next[2], rows[2], "a row read earlier keeps its earlier time");
  assert.equal(next.length, rows.length, "an unknown id adds nothing");
});

test("mark all read keeps the earlier time of rows already read", () => {
  const rows = [
    { id: "a", readAt: null },
    { id: "b", readAt: T1 },
  ];
  const next = applyReadAll(rows, NOW);
  assert.equal(next[0]?.readAt, NOW);
  assert.equal(next[1]?.readAt, T1);
});

test("a later page adds only rows not already listed", () => {
  const items = [{ id: "a", readAt: null }];
  const next = mergePage(items, {
    data: [
      { id: "a", readAt: null },
      { id: "b", readAt: null },
    ],
  });
  assert.deepEqual(
    next.map((row) => row.id),
    ["a", "b"],
  );
});

test("a row link is followed only when it is a path inside this site", () => {
  assert.equal(safeLinkPath(null), null);
  assert.equal(safeLinkPath(""), null);
  assert.equal(safeLinkPath("https://evil.example/steal"), null);
  assert.equal(safeLinkPath("//evil.example/steal"), null);
  assert.equal(safeLinkPath("/\\evil.example"), null);
  assert.equal(safeLinkPath("javascript:alert(1)"), null);
  assert.equal(safeLinkPath("bookings/EB-7K3Q9P"), null);
  assert.equal(safeLinkPath("/bookings/EB-7K3Q9P"), "/bookings/EB-7K3Q9P");
  assert.equal(safeLinkPath("/?chat=open"), "/?chat=open");
});
