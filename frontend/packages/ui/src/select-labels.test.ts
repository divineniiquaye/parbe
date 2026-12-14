import assert from "node:assert/strict";
import { test } from "node:test";

import { labelMap, summarizeValues, valueText } from "./select-labels.ts";

const RECORD = { garden: "Garden", pool: "Pool", parking: "Parking" };

test("the record form of items is used as the label map", () => {
  assert.equal(labelMap(RECORD), RECORD);
  assert.equal(labelMap(undefined), undefined, "no items: Base UI resolves labels itself");
});

test("the array form of items maps each value to its label", () => {
  const labels = labelMap([
    { value: "garden", label: "Garden" },
    { value: "pool", label: "Pool" },
  ]);
  assert.deepEqual(labels, { garden: "Garden", pool: "Pool" });
});

test("grouped arrays of items are flattened into one label map", () => {
  const labels = labelMap([
    { value: undefined, items: [{ value: "garden", label: "Garden" }] },
    { value: undefined, items: [{ value: "pool", label: "Pool" }] },
  ]);
  assert.deepEqual(labels, { garden: "Garden", pool: "Pool" });
});

test("multiple values name up to two choices by label, never by raw value", () => {
  const labels = labelMap([
    { value: "garden", label: "Garden" },
    { value: "pool", label: "Pool" },
  ]);
  assert.equal(summarizeValues(["garden", "pool"], labels), "Garden, Pool");
  assert.equal(summarizeValues(["pool"], labels), "Pool");
  assert.equal(summarizeValues(["garden", "pool"], RECORD), "Garden, Pool");
});

test("three or more values are counted", () => {
  assert.equal(summarizeValues(["garden", "pool", "parking"], RECORD), "3 selected");
});

test("no values gives no summary, so the placeholder shows", () => {
  assert.equal(summarizeValues([], RECORD), null);
});

test("a value without a label falls back to the value itself", () => {
  assert.equal(summarizeValues(["unknown"], RECORD), "unknown");
  assert.equal(valueText("unknown", undefined), "unknown");
});

test("object values have no text and never print as [object Object]", () => {
  assert.equal(valueText({ id: 1 }, RECORD), "");
  assert.equal(summarizeValues([{ id: 1 }], RECORD), "");
});
