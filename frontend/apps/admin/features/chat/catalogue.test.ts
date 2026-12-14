import assert from "node:assert/strict";
import { test } from "node:test";

import { movePair } from "./catalogue.ts";

/*
 * Up/Down ordering (design-tokens.md §8.8). Negative first: the first row cannot move up, the last
 * cannot move down, and a missing row or a shared position changes nothing.
 */

const ROWS = [
  { id: "a", position: 0 },
  { id: "b", position: 1 },
  { id: "c", position: 2 },
];

test("the first row cannot move up and the last cannot move down", () => {
  assert.equal(movePair(ROWS, 0, "up"), null);
  assert.equal(movePair(ROWS, 2, "down"), null);
});

test("a row out of range or a shared position changes nothing", () => {
  assert.equal(movePair(ROWS, -1, "up"), null);
  assert.equal(movePair(ROWS, 3, "down"), null);
  assert.equal(movePair([], 0, "up"), null);
  assert.equal(
    movePair(
      [
        { id: "a", position: 1 },
        { id: "b", position: 1 },
      ],
      1,
      "up",
    ),
    null,
  );
});

test("moving up swaps with the row above", () => {
  assert.deepEqual(movePair(ROWS, 1, "up"), [
    { id: "b", position: 0 },
    { id: "a", position: 1 },
  ]);
  assert.deepEqual(movePair(ROWS, 2, "up"), [
    { id: "c", position: 1 },
    { id: "b", position: 2 },
  ]);
});

test("moving down swaps with the row below", () => {
  assert.deepEqual(movePair(ROWS, 0, "down"), [
    { id: "a", position: 1 },
    { id: "b", position: 0 },
  ]);
  assert.deepEqual(movePair(ROWS, 1, "down"), [
    { id: "b", position: 2 },
    { id: "c", position: 1 },
  ]);
});

test("non-consecutive stored positions still swap values exactly", () => {
  assert.deepEqual(
    movePair(
      [
        { id: "a", position: 4 },
        { id: "b", position: 9 },
      ],
      1,
      "up",
    ),
    [
      { id: "b", position: 4 },
      { id: "a", position: 9 },
    ],
  );
});
