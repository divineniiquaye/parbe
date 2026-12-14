/*
 * Pure scale, bar and label rules for the hand-written SVG charts (design-tokens.md §8.9). No React
 * here, so the rules are unit-tested with `node --test`. Every number that reaches an SVG attribute
 * goes through this file: non-finite input becomes 0, ticks are finite and ascending, a plotted
 * position is inside the plot, every bar is at least one pixel wide, and every x label is inside
 * the SVG.
 */

const MAX_SCALE = 1e300;

const NARROW_WIDTH = 640;

const DEFAULT_INTERVALS = 3;
const MIN_INTERVALS = 2;
const MAX_INTERVALS = 8;

export const CHAR_WIDTH = 7.5;
const TICK_GUTTER_MIN = 40;
const TICK_GUTTER_GAP = 12;
const PAD_RIGHT = 8;
const MIN_BAR_WIDTH = 1;
const MAX_BAR_WIDTH = 48;
const BAR_GAP = 2;
const GAP_SHARE = 0.2;
const GROUP_FILL = 0.72;
const LABEL_GAP = 12;

export interface AxisScale {
  min: number;
  max: number;
  ticks: number[];
}

export function sanitizeValue(value: number): number {
  if (!Number.isFinite(value)) return 0;
  const capped = Math.min(MAX_SCALE, Math.max(-MAX_SCALE, value));
  // Adding zero turns negative zero into zero, so it never prints as "-0".
  return capped + 0;
}

function niceStep(raw: number): number {
  if (!(raw > 0) || !Number.isFinite(raw)) return 1;
  const exponent = Math.floor(Math.log10(raw));
  const base = 10 ** exponent;
  const fraction = raw / base;
  const multiple =
    fraction <= 1 ? 1 : fraction <= 2 ? 2 : fraction <= 2.5 ? 2.5 : fraction <= 5 ? 5 : 10;
  const step = multiple * base;
  // A denormal `raw` underflows `base` to 0. Fall back to a unit step rather than dividing by zero.
  return step > 0 && Number.isFinite(step) ? step : 1;
}

export function axisScale(
  values: readonly number[],
  intervals: number = DEFAULT_INTERVALS,
): AxisScale {
  const count = Number.isFinite(intervals)
    ? Math.min(Math.max(Math.trunc(intervals), MIN_INTERVALS), MAX_INTERVALS)
    : DEFAULT_INTERVALS;

  let low = 0;
  let high = 0;
  for (const raw of values) {
    const value = sanitizeValue(raw);
    if (value < low) low = value;
    if (value > high) high = value;
  }
  if (high === low) high = count;

  // The step must fit the data in `count` steps. When the first guess does not, a step as wide as
  // the data always does: the data then spans at most two steps, and `count` is at least two.
  let step = niceStep((high - low) / count);
  if (Math.ceil(high / step) - Math.floor(low / step) > count) step = niceStep(high - low);
  const first = Math.floor(low / step);
  const ticks: number[] = [];
  for (let k = 0; k <= count; k += 1) {
    ticks.push(Number(((first + k) * step).toPrecision(12)) + 0);
  }
  return { min: ticks[0] ?? 0, max: ticks.at(-1) ?? 0, ticks };
}

export function plotY(value: number, scale: AxisScale, top: number, height: number): number {
  const span = scale.max - scale.min;
  if (!(span > 0) || !Number.isFinite(span)) return top + height;
  const clamped = Math.min(scale.max, Math.max(scale.min, sanitizeValue(value)));
  const fraction = (clamped - scale.min) / span;
  return top + height - fraction * height;
}

export function labelBudget(width: number): number {
  return width < NARROW_WIDTH ? 8 : 16;
}

export function labelIndexes(count: number, budget: number, minStep = 1): number[] {
  const points = Number.isFinite(count) ? Math.max(0, Math.floor(count)) : 0;
  if (points === 0) return [];
  const limit = Number.isFinite(budget) ? Math.max(1, Math.floor(budget)) : 1;
  const floorStep = Number.isFinite(minStep) ? Math.max(1, Math.ceil(minStep)) : 1;
  const every = Math.max(Math.ceil(points / limit), floorStep);
  const indexes: number[] = [];
  for (let index = 0; index < points; index += every) indexes.push(index);
  return indexes;
}

export function textWidth(chars: number): number {
  return Number.isFinite(chars) && chars > 0 ? chars * CHAR_WIDTH : 0;
}

function clampTo(value: number, low: number, high: number): number {
  return Math.min(Math.max(value, low), Math.max(low, high));
}

export interface BarGeometryInput {
  width: number;
  rows: number;
  series: number;
  tickChars: number;
  labelChars: readonly number[];
  budget: number;
}

export interface BarGeometry {
  plotLeft: number;
  plotRight: number;
  groupWidth: number;
  barWidth: number;
  series: 1 | 2;
  barX: number[];
  labels: { index: number; x: number }[];
}

export function barGeometry(input: BarGeometryInput): BarGeometry {
  const width = Number.isFinite(input.width) ? Math.max(0, input.width) : 0;
  const rows = Number.isFinite(input.rows) ? Math.max(0, Math.floor(input.rows)) : 0;
  const series: 1 | 2 = input.series >= 2 ? 2 : 1;

  const halves = input.labelChars.map((chars) => textWidth(chars) / 2);
  const longestHalf = halves.reduce((most, half) => Math.max(most, half), 0);
  const edge = Math.ceil(longestHalf);

  const plotLeft = Math.max(
    TICK_GUTTER_MIN,
    Math.ceil(textWidth(input.tickChars)) + TICK_GUTTER_GAP,
    edge,
  );
  const plotRight = Math.max(plotLeft + 1, width - Math.max(PAD_RIGHT, edge));
  const groupWidth = (plotRight - plotLeft) / Math.max(1, rows);

  const gap = Math.min(BAR_GAP, groupWidth * GAP_SHARE);
  const barWidth = clampTo(
    ((groupWidth - gap * (series - 1)) * GROUP_FILL) / series,
    MIN_BAR_WIDTH,
    MAX_BAR_WIDTH,
  );
  const inset = (groupWidth - (barWidth * series + gap * (series - 1))) / 2;
  const barX: number[] = [];
  for (let row = 0; row < rows; row += 1) {
    for (let index = 0; index < series; index += 1) {
      const x = plotLeft + row * groupWidth + inset + index * (barWidth + gap);
      barX.push(clampTo(x, plotLeft, plotRight - barWidth));
    }
  }

  const labelStep = groupWidth > 0 ? Math.ceil((2 * longestHalf + LABEL_GAP) / groupWidth) : 1;
  const labels = labelIndexes(rows, input.budget, labelStep).map((index) => {
    const half = halves[index] ?? 0;
    const centre = plotLeft + (index + 0.5) * groupWidth;
    return { index, x: width >= 2 * half ? clampTo(centre, half, width - half) : width / 2 };
  });

  return { plotLeft, plotRight, groupWidth, barWidth, series, barX, labels };
}
