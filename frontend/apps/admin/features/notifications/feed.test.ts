import assert from "node:assert/strict";
import { test } from "node:test";

import {
  announcement,
  applyRead,
  applyReadAll,
  bellBadge,
  mergePage,
  unreadWords,
} from "./feed.ts";
import type { InAppNotification } from "./types.ts";

function row(id: string, readAt: string | null = null): InAppNotification {
  return {
    id,
    event: "booking.confirmed",
    title: `Title ${id}`,
    body: `Body ${id}`,
    linkPath: null,
    createdAt: "2026-12-03T10:00:00Z",
    readAt,
  };
}

test("the bell shows the unread count, '9+' above nine, and no pill at zero", () => {
  assert.equal(bellBadge(0), null);
  assert.deepEqual(bellBadge(3), { label: "3", srText: "3 unread notifications" });
  assert.deepEqual(bellBadge(1), { label: "1", srText: "1 unread notification" });
  assert.equal(bellBadge(9)?.label, "9");
  assert.equal(bellBadge(10)?.label, "9+");
  assert.equal(bellBadge(250)?.label, "9+");
  assert.equal(bellBadge(250)?.srText, "250 unread notifications");
  assert.equal(unreadWords(0), "0 unread notifications");
});

test("the count is announced only when it increases after the first load", () => {
  assert.equal(announcement(null, 3), null, "the first load is silent");
  assert.equal(announcement(3, 3), null, "no change is silent");
  assert.equal(announcement(3, 1), null, "a drop is silent");
  assert.equal(announcement(1, 3), "You have 3 unread notifications.");
});

test("marking rows read changes only the rows named, and unknown ids change nothing", () => {
  const items = [row("a"), row("b"), row("c", "2026-12-02T08:00:00Z")];
  const next = applyRead(items, ["a", "zz", "c"], "2026-12-03T12:00:00Z");
  const [a, b, c] = next;
  assert.equal(a?.readAt, "2026-12-03T12:00:00Z");
  assert.equal(b, items[1], "an unnamed row keeps its reference");
  assert.equal(c, items[2], "an already read row keeps its earlier time");
  assert.equal(next.length, 3);
});

test("mark all read sets every unread row and keeps the earlier time of a read one", () => {
  const items = [row("a"), row("b", "2026-12-02T08:00:00Z")];
  const next = applyReadAll(items, "2026-12-03T12:00:00Z");
  assert.deepEqual(
    next.map((item) => item.readAt),
    ["2026-12-03T12:00:00Z", "2026-12-02T08:00:00Z"],
  );
});

test("a later page appends rows it has not shown and never repeats one", () => {
  const first = [row("a"), row("b")];
  const page = { data: [row("b"), row("c")], nextCursor: null, unreadCount: 2 };
  const merged = mergePage(first, page);
  assert.deepEqual(
    merged.map((item) => item.id),
    ["a", "b", "c"],
  );
});
