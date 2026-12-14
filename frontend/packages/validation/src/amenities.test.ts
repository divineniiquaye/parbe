import assert from "node:assert/strict";
import { test } from "node:test";

import { amenities, amenityGroups, MAX_AMENITIES } from "./amenities.ts";

const SNAKE_CASE = /^[a-z0-9]+(_[a-z0-9]+)*$/;

test("catalogue values are unique, snake_case and at most 40 characters", () => {
  const values = amenities.map((item) => item.value);
  assert.equal(new Set(values).size, values.length, "a value appears twice");
  for (const value of values) {
    assert.match(value, SNAKE_CASE, `${value} is not snake_case`);
    assert.ok(value.length <= 40, `${value} is longer than 40 characters`);
  }
});

test("catalogue labels are unique, ignoring case, and never empty", () => {
  const labels = amenities.map((item) => item.label.trim().toLowerCase());
  assert.equal(new Set(labels).size, labels.length, "a label appears twice");
  for (const label of labels) assert.ok(label.length > 0, "a label is empty");
});

test("every group is named once and holds at least one amenity", () => {
  assert.equal(new Set(amenityGroups).size, amenityGroups.length, "a group is listed twice");
  for (const group of amenityGroups) {
    assert.ok(
      amenities.some((item) => item.group === group),
      `${group} has no amenities`,
    );
  }
});

test("every amenity sits in a listed group", () => {
  const groups = new Set<string>(amenityGroups);
  for (const item of amenities) {
    assert.ok(groups.has(item.group), `${item.value} is in an unlisted group`);
  }
});

test("the catalogue fits the per-property limit and keeps its breadth", () => {
  assert.ok(
    amenities.length <= MAX_AMENITIES,
    `${amenities.length} amenities exceed the limit of ${MAX_AMENITIES}`,
  );
  assert.ok(amenities.length >= 170, `only ${amenities.length} amenities; keep at least 170`);
});
