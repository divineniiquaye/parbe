import assert from "node:assert/strict";
import { test } from "node:test";

import {
  axisScale,
  type AxisScale,
  barGeometry,
  labelBudget,
  labelIndexes,
  plotY,
  sanitizeValue,
  textWidth,
} from "./chart-scale.ts";

const PLOT = { top: 8, height: 200 } as const;
const BOTTOM = PLOT.top + PLOT.height;

function inPlot(value: number, scale: AxisScale): number {
  const y = plotY(value, scale, PLOT.top, PLOT.height);
  assert.ok(Number.isFinite(y), `plotY(${value}) is finite, got ${y}`);
  assert.ok(y >= PLOT.top && y <= BOTTOM, `plotY(${value}) = ${y} stays inside the plot`);
  return y;
}

function assertUsableScale(scale: AxisScale, label: string): void {
  assert.ok(scale.ticks.length >= 2, `${label}: at least two ticks`);
  assert.ok(scale.ticks.length <= 9, `${label}: at most nine ticks, got ${scale.ticks.length}`);
  for (const tick of scale.ticks) {
    assert.ok(Number.isFinite(tick), `${label}: tick ${tick} is finite`);
  }
  for (let i = 1; i < scale.ticks.length; i += 1) {
    assert.ok(scale.ticks[i - 1]! < scale.ticks[i]!, `${label}: ticks ascend`);
  }
  assert.equal(scale.ticks[0], scale.min, `${label}: first tick is the domain minimum`);
  assert.equal(scale.ticks.at(-1), scale.max, `${label}: last tick is the domain maximum`);
  assert.ok(scale.min <= 0 && scale.max >= 0, `${label}: the domain includes zero`);
  assert.ok(scale.max > scale.min, `${label}: the domain has a positive span`);
}

test("empty data gives a usable whole-number axis from zero", () => {
  const scale = axisScale([]);
  assertUsableScale(scale, "empty");
  assert.deepEqual(scale.ticks, [0, 1, 2, 3]);
});

test("all-zero values do not divide by a zero span", () => {
  const scale = axisScale([0, 0, 0]);
  assertUsableScale(scale, "all zero");
  assert.deepEqual(scale.ticks, [0, 1, 2, 3]);
  assert.equal(inPlot(0, scale), BOTTOM, "zero sits on the baseline");
});

test("the axis always has four gridlines, whatever the data (design-tokens.md §8.9)", () => {
  const samples: number[][] = [
    [],
    [0],
    [84],
    [-5, 3],
    [7],
    [0.001, 0.002],
    [1e300, -1e300],
    [5e-324],
    [3, 17, 99],
    [-30, -1, 0, 0.5, 2, 17, 99],
    Array.from({ length: 400 }, (_, i) => (i * 37) % 113),
  ];
  for (const values of samples) {
    const scale = axisScale(values);
    assert.equal(scale.ticks.length, 4, `values starting ${values.slice(0, 3)}: four gridlines`);
    assert.ok(
      scale.min <= Math.min(0, ...values.map(sanitizeValue)),
      "the axis covers the lowest value",
    );
    assert.ok(
      scale.max >= Math.max(0, ...values.map(sanitizeValue)),
      "the axis covers the highest value",
    );
  }
});

test("a single point is ticked to cover it and plotted inside the plot", () => {
  const scale = axisScale([84]);
  assertUsableScale(scale, "single point");
  assert.ok(scale.max >= 84, "the top tick covers the value");
  inPlot(84, scale);
});

test("400 points give finite ticks and never render outside the plot", () => {
  const values = Array.from({ length: 400 }, (_, i) => (i * 37) % 113);
  const scale = axisScale(values);
  assertUsableScale(scale, "400 points");
  for (const value of values) inPlot(value, scale);
});

test("negative input is ticked below zero and plotted inside the plot", () => {
  const values = [-5, -20, 10];
  const scale = axisScale(values);
  assertUsableScale(scale, "negative");
  assert.ok(scale.min <= -20, "the bottom tick covers the most negative value");
  assert.ok(scale.max >= 10, "the top tick covers the largest value");
  for (const value of values) inPlot(value, scale);
});

test("only negative input still has a positive span and finite ticks", () => {
  const scale = axisScale([-7, -3]);
  assertUsableScale(scale, "only negative");
  assert.ok(scale.min <= -7);
  inPlot(-7, scale);
});

test("NaN and infinite values are treated as zero, never as NaN ticks", () => {
  assert.equal(sanitizeValue(Number.NaN), 0);
  assert.equal(sanitizeValue(Number.POSITIVE_INFINITY), 0);
  assert.equal(sanitizeValue(Number.NEGATIVE_INFINITY), 0);
  assert.equal(sanitizeValue(-0), 0, "negative zero is plain zero");
  const scale = axisScale([Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY, 3]);
  assertUsableScale(scale, "non-finite");
});

test("huge and tiny magnitudes keep finite ticks", () => {
  assertUsableScale(axisScale([1e308, 5e307]), "huge");
  assertUsableScale(axisScale([Number.MAX_VALUE]), "max value");
  assertUsableScale(axisScale([5e-324]), "denormal");
  assertUsableScale(axisScale([-Number.MAX_VALUE, Number.MAX_VALUE]), "both extremes");
});

test("a bad interval count is clamped and still gives a usable axis", () => {
  assertUsableScale(axisScale([10, 20], 0), "zero intervals");
  assertUsableScale(axisScale([10, 20], Number.NaN), "NaN intervals");
  assertUsableScale(axisScale([10, 20], 1000), "many intervals");
});

test("label budget is 8 at narrow widths and 16 at wide ones", () => {
  assert.equal(labelBudget(360), 8);
  assert.equal(labelBudget(639), 8);
  assert.equal(labelBudget(640), 16);
  assert.equal(labelBudget(1440), 16);
});

test("x labels never exceed the budget and are spaced evenly", () => {
  for (const budget of [8, 16]) {
    for (const count of [0, 1, 2, 7, 8, 9, 16, 17, 31, 400]) {
      const indexes = labelIndexes(count, budget);
      assert.ok(indexes.length <= budget, `${count} points, budget ${budget}: ${indexes.length}`);
      for (let i = 0; i < indexes.length; i += 1) {
        const index = indexes[i]!;
        assert.ok(index >= 0 && index < count, `index ${index} is a real point`);
        if (i > 0) assert.ok(index > indexes[i - 1]!, "indexes ascend");
      }
    }
  }
  assert.deepEqual(labelIndexes(0, 8), []);
  assert.deepEqual(labelIndexes(1, 8), [0]);
  assert.equal(labelIndexes(400, 8).length, 8);
  assert.equal(labelIndexes(400, 16).length, 16);
});

test("labels keep a minimum spacing when the labels are wider than a point", () => {
  // Thirty points, budget 8, and a label that needs at least five points of room.
  const indexes = labelIndexes(30, 8, 5);
  assert.ok(indexes.length <= 8, `${indexes.length} labels`);
  for (let i = 1; i < indexes.length; i += 1) {
    assert.ok(indexes[i]! - indexes[i - 1]! >= 5, "neighbouring labels are five points apart");
  }
  assert.deepEqual(labelIndexes(30, 8, 1), labelIndexes(30, 8), "a minimum of one changes nothing");
  for (const spacing of [0, -3, Number.NaN]) {
    assert.deepEqual(
      labelIndexes(30, 8, spacing),
      labelIndexes(30, 8),
      `spacing ${spacing} is ignored`,
    );
  }
});

test("bad counts and budgets are clamped, never thrown or looped on", () => {
  assert.deepEqual(labelIndexes(-3, 8), []);
  assert.deepEqual(labelIndexes(Number.NaN, 8), []);
  assert.deepEqual(labelIndexes(400, 0), [0], "a budget below one still shows one label");
  assert.ok(labelIndexes(10.7, 8).length <= 8);
});

test("values never render outside the plot, however far out of range", () => {
  const scale = axisScale([0, 50]);
  assert.equal(inPlot(1e9, scale), PLOT.top, "huge values stop at the top edge");
  assert.equal(inPlot(-1e9, scale), BOTTOM, "huge negatives stop at the baseline edge");
  assert.equal(inPlot(Number.NaN, scale), BOTTOM, "NaN is zero, drawn on the baseline");
});

test("a bigger value never sits lower than a smaller one", () => {
  const values = [-30, -1, 0, 0.5, 2, 17, 99];
  const scale = axisScale(values);
  let previous = Number.POSITIVE_INFINITY;
  for (const value of values) {
    const y = inPlot(value, scale);
    assert.ok(y <= previous, `${value} at ${y} is not below the value before it`);
    previous = y;
  }
});

function geometryFor(
  width: number,
  rows: number,
  series: number,
  lengths: readonly number[] = [6],
) {
  return barGeometry({
    width,
    rows,
    series,
    tickChars: 3,
    labelChars: Array.from({ length: rows }, (_, i) => lengths[i % lengths.length] ?? 6),
    budget: labelBudget(width),
  });
}

for (const width of [360, 1440]) {
  for (const rows of [90, 365, 400]) {
    for (const series of [1, 2]) {
      test(`${rows} points, ${series} series at ${width}px: bars are at least 1px and inside the plot`, () => {
        const geometry = geometryFor(width, rows, series);
        assert.ok(geometry.barWidth >= 1, `bar ${geometry.barWidth}px is at least 1px`);
        assert.equal(geometry.barX.length, rows * series, "one x per bar");
        for (const x of geometry.barX) {
          assert.ok(Number.isFinite(x), `bar x ${x} is finite`);
          assert.ok(x >= geometry.plotLeft, `bar at ${x} starts inside the plot`);
          assert.ok(
            x + geometry.barWidth <= geometry.plotRight + 1e-9,
            `bar at ${x} ends inside the plot`,
          );
        }
        assert.ok(geometry.labels.length <= labelBudget(width), "labels within budget");
      });
    }
  }
}

test("wide groups keep a 2px gap between their two bars", () => {
  const geometry = geometryFor(1440, 30, 2);
  const gap = geometry.barX[1]! - geometry.barX[0]! - geometry.barWidth;
  assert.ok(Math.abs(gap - 2) < 1e-9, `gap ${gap}px`);
});

test("the plot stays inside the SVG and fits the value gutter", () => {
  for (const width of [360, 640, 1440]) {
    const geometry = geometryFor(width, 90, 2);
    assert.ok(geometry.plotLeft >= 40, "the gutter is at least 40px");
    assert.ok(geometry.plotRight <= width, "the plot ends inside the SVG");
  }
  const wide = barGeometry({
    width: 360,
    rows: 3,
    series: 1,
    tickChars: 10,
    labelChars: [6, 6, 6],
    budget: 8,
  });
  assert.ok(wide.plotLeft >= textWidth(10) + 12, "a long value label widens the gutter");
});

test("x labels stay inside the SVG at both edges and never overlap", () => {
  for (const width of [360, 1440]) {
    for (const rows of [2, 9, 17, 31, 90, 365, 400]) {
      for (const lengths of [[6], [6, 11]]) {
        const geometry = geometryFor(width, rows, 2, lengths);
        assert.ok(geometry.labels.length <= labelBudget(width), "labels within budget");
        let previous: { x: number; half: number } | undefined;
        for (const label of geometry.labels) {
          const half = textWidth(lengths[label.index % lengths.length] ?? 6) / 2;
          assert.ok(label.x - half >= 0, `label ${label.index} at ${label.x} clears the left edge`);
          assert.ok(
            label.x + half <= width,
            `label ${label.index} at ${label.x} clears the right edge of ${width}px`,
          );
          if (previous) {
            assert.ok(
              label.x - previous.x >= previous.half + half,
              `label ${label.index} does not overlap the one before it`,
            );
          }
          previous = { x: label.x, half };
        }
      }
    }
  }
});

test("a label wider than the whole SVG is centred, never NaN", () => {
  const geometry = geometryFor(20, 3, 1, [40]);
  for (const label of geometry.labels) assert.ok(Number.isFinite(label.x), "label x is finite");
  assert.equal(geometry.labels[0]?.x, 10, "it is centred in the SVG");
});
