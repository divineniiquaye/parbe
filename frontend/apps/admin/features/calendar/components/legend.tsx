"use client";

import { buttonClass, cn, MonoLabel, Popover, PopoverContent, PopoverTrigger } from "@superhost/ui";

import type { BarStyle } from "../layout";
import { barVisual, hatchStyle } from "./entry-bar";

/* Every bar style with its words (design-tokens.md §7.2): status is never colour-only. */

interface LegendItem {
  style: BarStyle;
  title: string;
  detail: string;
}

const ITEMS: LegendItem[] = [
  {
    style: "confirmed",
    title: "Confirmed stay",
    detail: "Ink bar with the guest name and the nights.",
  },
  {
    style: "request",
    title: "Website request",
    detail: "Terracotta bar, dashed border, REQUEST and the hold countdown.",
  },
  {
    style: "tentative",
    title: "Tentative stay",
    detail: "Paper bar with a dashed border and TENTATIVE.",
  },
  {
    style: "checked_out",
    title: "Checked out",
    detail: "Sand bar; the stay has ended.",
  },
  {
    style: "block",
    title: "Blocked dates",
    detail: "Hatched mist bar with BLOCKED and the reason.",
  },
];

const SOURCES = [
  { tag: "ICAL", detail: "Imported from a channel calendar; read-only here." },
  { tag: "WEB", detail: "Sent by a guest on the website." },
];

export function CalendarLegend() {
  return (
    <Popover>
      <PopoverTrigger className={buttonClass({ variant: "ghost", size: "sm" })}>
        Legend
      </PopoverTrigger>
      <PopoverContent align="end" className="w-[min(22rem,calc(100vw-2rem))]">
        <MonoLabel>Bar styles</MonoLabel>
        <ul className="m-0 mt-3 flex list-none flex-col gap-3 p-0">
          {ITEMS.map((item) => (
            <LegendRow key={item.style} item={item} />
          ))}
          <li className="flex items-start gap-3">
            <span className="mt-0.5 flex shrink-0 gap-1">
              {SOURCES.map((source) => (
                <span
                  key={source.tag}
                  className="rounded-tag border border-slate px-1 font-mono text-[10px] leading-4 uppercase text-slate"
                >
                  {source.tag}
                </span>
              ))}
            </span>
            <span className="font-sans text-body-sm text-slate">
              A tag inside the bar names where it came from.
            </span>
          </li>
          <li className="font-sans text-body-sm text-slate">
            A turnover day is split at its midpoint: the leaving stay ends and the arriving stay
            begins there.
          </li>
        </ul>
      </PopoverContent>
    </Popover>
  );
}

function LegendRow({ item }: { item: LegendItem }) {
  const visual = barVisual(item.style);
  return (
    <li className="flex items-start gap-3">
      <span
        aria-hidden="true"
        className={cn("mt-1 h-4 w-10 shrink-0 rounded-btn-sm", visual.className)}
        style={hatchStyle(visual.hatch)}
      />
      <span className="min-w-0 font-sans text-body-sm text-slate">
        <span className="font-medium text-ink">{item.title}.</span> {item.detail}
      </span>
    </li>
  );
}
