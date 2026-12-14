"use client";

import { type RefObject, useEffect, useMemo, useRef, useState } from "react";

import {
  Accordion,
  AccordionHeader,
  AccordionItem,
  AccordionPanel,
  AccordionTrigger,
} from "./accordion";
import {
  axisScale,
  type AxisScale,
  barGeometry,
  labelBudget,
  plotY,
  sanitizeValue,
} from "./chart-scale";
import { cn } from "./cn";
import { EmptyState } from "./empty-state";
import { Table, TBody, TCell, THead, TRow } from "./table";

export type BarChartTone = "ink" | "terracotta";

export interface BarChartSeries {
  name: string;
  tone: BarChartTone;
}

export interface BarChartRow {
  label: string;
  values: readonly number[];
}

export interface BarValueFormat extends Intl.NumberFormatOptions {
  prefix?: string;
  suffix?: string;
}

export type BarValueFormatter = BarValueFormat | ((value: number) => string);

export interface BarChartProps {
  data: readonly BarChartRow[];
  series: readonly [BarChartSeries] | readonly [BarChartSeries, BarChartSeries];
  valueFormat?: BarValueFormatter;
  title: string;
  description?: string;
  className?: string;
}

const seriesKey = (item: BarChartSeries): string => `${item.tone}:${item.name}`;

const FILL: Record<BarChartTone, string> = { ink: "fill-ink", terracotta: "fill-terracotta" };
const SWATCH: Record<BarChartTone, string> = { ink: "bg-ink", terracotta: "bg-terracotta" };

const FIRST_PAINT_WIDTH = 640;
const NARROW_WIDTH = 640;
const HEIGHT_WIDE = 240;
const HEIGHT_NARROW = 180;
const PAD_TOP = 8;
const PAD_BOTTOM = 28;

function toFormatter(spec: BarValueFormatter | undefined): (value: number) => string {
  if (typeof spec === "function") return spec;
  const { prefix = "", suffix = "", ...options }: BarValueFormat = spec ?? {};
  const digitsGiven =
    options.minimumFractionDigits !== undefined || options.maximumFractionDigits !== undefined;
  const numbers = new Intl.NumberFormat(
    "en-GB",
    digitsGiven ? options : { maximumFractionDigits: 2, ...options },
  );
  return (value) => {
    const text = numbers.format(value);
    // The sign stays in front of the prefix: "-£5", not "£-5".
    const sign = text.startsWith("-") ? "-" : "";
    return `${sign}${prefix}${text.slice(sign.length)}${suffix}`;
  };
}

interface Bar {
  key: string;
  x: number;
  y: number;
  width: number;
  height: number;
  tone: BarChartTone;
  title: string;
}

interface XLabel {
  key: string;
  x: number;
  text: string;
}

function useMeasuredWidth(ref: RefObject<HTMLDivElement | null>): number {
  const [width, setWidth] = useState(FIRST_PAINT_WIDTH);
  useEffect(() => {
    const element = ref.current;
    if (!element) return undefined;
    const measure = () => {
      const next = Math.floor(element.clientWidth);
      if (next > 0) setWidth(next);
    };
    measure();
    if (typeof ResizeObserver === "undefined") return undefined;
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [ref]);
  return width;
}

function summarise(
  title: string,
  data: readonly BarChartRow[],
  series: readonly BarChartSeries[],
  format: (value: number) => string,
): string {
  let best = { value: Number.NEGATIVE_INFINITY, label: "", series: "" };
  for (const row of data) {
    series.forEach((item, index) => {
      const value = sanitizeValue(row.values[index] ?? 0);
      if (value > best.value) best = { value, label: row.label, series: item.name };
    });
  }
  const name = title.trim().replace(/[.!?:;,]+$/, "");
  const first = data[0]?.label ?? "";
  const last = data.at(-1)?.label ?? first;
  const seriesPart = series.length > 1 ? ` for ${best.series}` : "";
  return `${name}, ${first} to ${last}, highest ${format(best.value)}${seriesPart} on ${best.label}.`;
}

interface PlotProps {
  data: readonly BarChartRow[];
  series: readonly BarChartSeries[];
  format: (value: number) => string;
  summary: string;
}

function Plot({ data, series, format, summary }: PlotProps) {
  const frame = useRef<HTMLDivElement>(null);
  const width = useMeasuredWidth(frame);
  const height = width < NARROW_WIDTH ? HEIGHT_NARROW : HEIGHT_WIDE;

  const values = data.map((row) => series.map((_, index) => sanitizeValue(row.values[index] ?? 0)));
  const scale: AxisScale = axisScale(values.flat());

  const geometry = barGeometry({
    width,
    rows: data.length,
    series: series.length,
    tickChars: Math.max(...scale.ticks.map((tick) => format(tick).length)),
    labelChars: data.map((row) => row.label.length),
    budget: labelBudget(width),
  });

  const plotTop = PAD_TOP;
  const plotHeight = Math.max(1, height - PAD_TOP - PAD_BOTTOM);
  const ticks = scale.ticks.map((tick) => ({
    tick,
    y: plotY(tick, scale, plotTop, plotHeight),
    text: format(tick),
  }));

  const baseline = plotY(0, scale, plotTop, plotHeight);
  const bars: Bar[] = [];
  data.forEach((row, rowIndex) => {
    series.forEach((item, seriesIndex) => {
      const value = sanitizeValue(row.values[seriesIndex] ?? 0);
      const top = plotY(value, scale, plotTop, plotHeight);
      bars.push({
        key: `${rowIndex}-${seriesIndex}`,
        x: geometry.barX[rowIndex * geometry.series + seriesIndex] ?? geometry.plotLeft,
        y: Math.min(top, baseline),
        width: geometry.barWidth,
        height: Math.abs(baseline - top),
        tone: item.tone,
        title: `${row.label}, ${item.name}: ${format(value)}`,
      });
    });
  });

  const labels: XLabel[] = geometry.labels.map(({ index, x }) => ({
    key: `${index}`,
    x,
    text: data[index]?.label ?? "",
  }));

  return (
    <div ref={frame} className="h-[180px] w-full @min-[640px]:h-[240px]">
      <svg
        role="img"
        aria-label={summary}
        viewBox={`0 0 ${width} ${height}`}
        className="block h-full w-full"
      >
        {ticks.map(({ tick, y, text }) => (
          <g key={tick}>
            <line
              x1={geometry.plotLeft}
              x2={geometry.plotRight}
              y1={y}
              y2={y}
              strokeWidth={1}
              className="stroke-mortar"
            />
            <text
              x={geometry.plotLeft - 8}
              y={y}
              textAnchor="end"
              dominantBaseline="middle"
              className="font-mono text-caption fill-slate"
            >
              {text}
            </text>
          </g>
        ))}
        {bars.map((bar) => (
          <rect
            key={bar.key}
            x={bar.x}
            y={bar.y}
            width={bar.width}
            height={bar.height}
            className={FILL[bar.tone]}
          >
            <title>{bar.title}</title>
          </rect>
        ))}
        {labels.map((label) => (
          <text
            key={label.key}
            x={label.x}
            y={height - 8}
            textAnchor="middle"
            className="font-mono text-caption fill-slate"
          >
            {label.text}
          </text>
        ))}
      </svg>
    </div>
  );
}

export function BarChart({
  data,
  series,
  valueFormat,
  title,
  description,
  className,
}: BarChartProps) {
  const items: readonly BarChartSeries[] = series;
  const format = useMemo(() => toFormatter(valueFormat), [valueFormat]);

  if (data.length === 0) {
    return (
      <div className={className}>
        <EmptyState label="NO DATA">No data for these dates.</EmptyState>
      </div>
    );
  }

  const summary = summarise(title, data, items, format);
  const tableLabel = `${title.trim()} data`;

  return (
    <div className={cn("@container flex min-w-0 flex-col gap-3", className)}>
      {description ? <p className="m-0 font-sans text-body-sm text-slate">{description}</p> : null}
      <ul className="m-0 flex list-none flex-wrap gap-x-5 gap-y-2 p-0 font-sans text-body-sm text-slate">
        {items.map((item) => (
          <li key={seriesKey(item)} className="flex items-center gap-2">
            <span aria-hidden="true" className={cn("size-3", SWATCH[item.tone])} />
            {item.name}
          </li>
        ))}
      </ul>
      <Plot data={data} series={items} format={format} summary={summary} />
      <Accordion>
        <AccordionItem value="table">
          <AccordionHeader>
            <AccordionTrigger>Show as table</AccordionTrigger>
          </AccordionHeader>
          <AccordionPanel>
            <Table label={tableLabel}>
              <THead>
                <TRow>
                  <TCell header>
                    <span className="sr-only">Period</span>
                  </TCell>
                  {items.map((item) => (
                    <TCell key={seriesKey(item)} header className="text-right">
                      {item.name}
                    </TCell>
                  ))}
                </TRow>
              </THead>
              <TBody>
                {data.map((row) => (
                  <TRow key={row.label}>
                    <TCell>{row.label}</TCell>
                    {items.map((item, index) => (
                      <TCell
                        key={seriesKey(item)}
                        label={item.name}
                        className="text-right font-mono tabular-nums"
                      >
                        {format(sanitizeValue(row.values[index] ?? 0))}
                      </TCell>
                    ))}
                  </TRow>
                ))}
              </TBody>
            </Table>
          </AccordionPanel>
        </AccordionItem>
      </Accordion>
    </div>
  );
}
