import type { Metadata } from "next";
import Link from "next/link";

import { CalendarBoard, getTimeline, gridStartFor, monthStart } from "@/features/calendar";
import { listListings } from "@/features/listings";
import { listProperties } from "@/features/properties";
import { ForbiddenState, PageHeader } from "@/features/shell";
import { addDays, isIsoDate, nightsBetween, todayIn } from "@/lib/dates";
import { getOrg, getOrgContext } from "@/lib/org";
import { canManage, canOperateStays } from "@/lib/roles";
import { ButtonLink, EmptyState } from "@superhost/ui";
import { TIMELINE_DEFAULT_DAYS, TIMELINE_MAX_DAYS } from "@superhost/validation";
import type { Property } from "@superhost/validation";

export const metadata: Metadata = { title: "Calendar" };

const SOURCES = ["manual", "ical", "website"] as const;
const EMPTY_ENTRIES: never[] = [];

// Constant element: react-perf (jsx-no-jsx-as-prop) flags JSX built inside the render.
const ADD_FIRST_PROPERTY = (
  <ButtonLink as={Link} href="/properties/new" size="sm">
    Add your first property
  </ButtonLink>
);

type Search = Record<string, string | string[] | undefined>;

function toArray(value: string | string[] | undefined): string[] {
  if (value === undefined) return [];
  return (Array.isArray(value) ? value : [value]).filter(Boolean);
}

function unique(values: string[]): string[] {
  return [...new Set(values)];
}

function toMonthChoice(property: Property | undefined) {
  return property ? { id: property.id, name: property.name } : null;
}

function first(value: string | string[] | undefined): string | undefined {
  return Array.isArray(value) ? value[0] : value;
}

export default async function CalendarPage({ searchParams }: { searchParams: Promise<Search> }) {
  const [context, org, properties] = await Promise.all([
    getOrgContext(),
    getOrg(),
    listProperties(false),
  ]);
  if (!canOperateStays(context.role)) {
    return (
      <>
        <PageHeader title="Calendar" />
        <ForbiddenState what="the calendar" />
      </>
    );
  }
  if (properties.data.length === 0) {
    return (
      <>
        <PageHeader title="Calendar" />
        <EmptyState label="Start here" action={ADD_FIRST_PROPERTY}>
          The calendar shows your homes once you have one. Add a property first.
        </EmptyState>
      </>
    );
  }

  const raw = await searchParams;
  const rawView = first(raw.view);
  const view = rawView === "timeline" || rawView === "month" ? rawView : null;
  const today = todayIn(org.timezone);

  const rawFrom = first(raw.from);
  const rawTo = first(raw.to);
  let from = isIsoDate(rawFrom) ? rawFrom : today;
  let to = isIsoDate(rawTo) ? rawTo : addDays(from, TIMELINE_DEFAULT_DAYS);
  const span = nightsBetween(from, to);
  if (span < 1) to = addDays(from, TIMELINE_DEFAULT_DAYS);
  if (span > TIMELINE_MAX_DAYS) to = addDays(from, TIMELINE_MAX_DAYS);

  const rawMonth = first(raw.month);
  const month = monthStart(isIsoDate(rawMonth) ? rawMonth : today);
  const gridStart = gridStartFor(month);
  const gridEnd = addDays(gridStart, 42);

  const known = new Set(properties.data.map((property) => property.id));
  const propertyIds = unique(toArray(raw.property).filter((id) => known.has(id)));
  const sources = unique(
    toArray(raw.source).filter((source): source is (typeof SOURCES)[number] =>
      SOURCES.includes(source as (typeof SOURCES)[number]),
    ),
  );
  const chosenProperty = properties.data.find((property) => property.id === propertyIds[0]);
  const needsTimeline = view !== "month";
  const needsMonth = view !== "timeline";
  const [timeline, monthTimeline, listings] = await Promise.all([
    needsTimeline ? getTimeline(propertyIds, from, to) : null,
    needsMonth ? getTimeline(chosenProperty ? [chosenProperty.id] : [], gridStart, gridEnd) : null,
    listListings(),
  ]);

  // Month view: the chosen property, else the first with stays in the month (a draft with an empty
  // calendar would otherwise be the landing view below 1024 px), else the first property.
  const monthShown =
    monthTimeline?.properties.find((property) => property.id === chosenProperty?.id) ??
    monthTimeline?.properties.find((property) => property.entries.length > 0) ??
    monthTimeline?.properties[0];
  const monthProperty =
    properties.data.find((property) => property.id === monthShown?.id) ?? chosenProperty;

  const monthChoice = toMonthChoice(monthProperty);
  const monthEntries = monthShown?.entries ?? EMPTY_ENTRIES;

  return (
    <>
      <PageHeader title="Calendar" />
      <CalendarBoard
        view={view}
        from={from}
        to={to}
        month={month}
        today={today}
        timeline={timeline}
        monthProperty={monthChoice}
        monthEntries={monthEntries}
        properties={properties.data}
        propertyIds={propertyIds}
        sources={sources}
        listings={listings}
        canManage={canManage(context.role)}
      />
    </>
  );
}
