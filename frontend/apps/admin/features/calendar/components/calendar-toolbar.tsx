"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useCallback, useMemo } from "react";

import {
  Button,
  ButtonLink,
  DateRangePicker,
  type DateRangePreset,
  type DateRangeValue,
  Field,
  FieldLabel,
  MonoLabel,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Tabs,
  TabsList,
  TabsTab,
} from "@superhost/ui";

import {
  addDays,
  calendarHref,
  type CalendarLocation,
  monthStart,
  monthTitle,
  shiftMonth,
} from "../layout";
import { CalendarLegend } from "./legend";

/* The toolbar of design-tokens.md §7.2: view tabs, window or month stepper, Today, properties,
 * sources, legend, and the two create actions. Every control writes the URL. */

const SOURCE_ITEMS = [
  { value: "manual", label: "Manual" },
  { value: "ical", label: "iCal" },
  { value: "website", label: "Website" },
] as const;

const SOURCE_OPTIONS = SOURCE_ITEMS.map((item) => ({ value: item.value, label: item.label }));
const MAX_WINDOW_DAYS = 93;
const WINDOW_NAMES = { from: "from", to: "to" };
const WINDOW_LABELS = { from: "From", to: "To" };

export interface ToolbarProperty {
  id: string;
  name: string;
}

export function CalendarToolbar({
  view,
  from,
  to,
  month,
  today,
  properties,
  propertyIds,
  monthPropertyId,
  sources,
  onBlockDates,
  canManage,
}: {
  view: CalendarLocation["view"];
  from: string;
  to: string;
  month: string;
  today: string;
  properties: ToolbarProperty[];
  propertyIds: string[];
  monthPropertyId: string;
  sources: string[];
  onBlockDates: () => void;
  canManage: boolean;
}) {
  const router = useRouter();
  const go = useCallback(
    (patch: Partial<CalendarLocation>) => {
      router.push(
        calendarHref({
          view,
          from,
          to,
          month,
          propertyIds,
          sources,
          ...patch,
        }),
      );
    },
    [router, view, from, to, month, propertyIds, sources],
  );

  const propertyItems = useMemo(
    () => properties.map((property) => ({ value: property.id, label: property.name })),
    [properties],
  );
  const presets = useMemo(() => presetsFor(today), [today]);
  const range = useMemo(() => ({ from, to }), [from, to]);
  const changeView = useCallback(
    (next: string) => {
      if (next === "month") {
        go({ view: "month", month, propertyIds: propertyIds.slice(0, 1) });
      } else {
        go({ view: "timeline" });
      }
    },
    [go, month, propertyIds],
  );
  const changeWindow = useCallback(
    (next: DateRangeValue | null) => {
      if (!next) {
        go({ from: today, to: addDays(today, 14) });
        return;
      }
      go({ from: next.from, to: next.to });
    },
    [go, today],
  );
  const todayClick = useCallback(() => {
    if (view === "month") go({ month: monthStart(today) });
    else go({ from: today, to: addDays(today, 14) });
  }, [go, today, view]);
  const previousMonth = useCallback(() => go({ month: shiftMonth(month, -1) }), [go, month]);
  const nextMonth = useCallback(() => go({ month: shiftMonth(month, 1) }), [go, month]);
  const changePropertyIds = useCallback((next: string[]) => go({ propertyIds: next }), [go]);
  const changeSingleProperty = useCallback(
    (next: string | null) => {
      if (next) go({ propertyIds: [next] });
    },
    [go],
  );
  const changeSources = useCallback((next: string[]) => go({ sources: next }), [go]);

  return (
    <div className="mb-4 rounded-card-sm bg-paper px-3 py-3 lg:sticky lg:top-0 lg:z-30 lg:px-4">
      <div className="flex flex-wrap items-end gap-x-4 gap-y-3">
        <Tabs value={view ?? "timeline"} onValueChange={changeView}>
          <TabsList aria-label="Calendar view">
            <TabsTab value="timeline">Timeline</TabsTab>
            <TabsTab value="month">Month</TabsTab>
          </TabsList>
        </Tabs>

        {view === "month" ? (
          <div className="flex w-full min-w-0 items-center justify-between gap-2 sm:w-auto">
            <Button variant="ghost" size="sm" onClick={previousMonth}>
              Previous
            </Button>
            <MonoLabel className="min-w-0 flex-1 text-center text-ink sm:min-w-36 sm:flex-none">
              {monthTitle(month)}
            </MonoLabel>
            <Button variant="ghost" size="sm" onClick={nextMonth}>
              Next
            </Button>
          </div>
        ) : (
          <Field className="min-w-full sm:min-w-64 sm:flex-1">
            <FieldLabel>Visible window</FieldLabel>
            <DateRangePicker
              label="Visible window"
              names={WINDOW_NAMES}
              labels={WINDOW_LABELS}
              value={range}
              onChange={changeWindow}
              minNights={1}
              maxNights={MAX_WINDOW_DAYS}
              presets={presets}
            />
          </Field>
        )}

        <Button variant="ghost" size="sm" onClick={todayClick}>
          Today
        </Button>

        {view === "month" ? (
          <Field className="w-full sm:w-56">
            <FieldLabel>Property</FieldLabel>
            <Select
              items={propertyItems}
              value={monthPropertyId || properties[0]?.id || null}
              onValueChange={changeSingleProperty}
            >
              <SelectTrigger size="sm">
                <SelectValue placeholder="Add a property" />
              </SelectTrigger>
              <SelectContent>
                {properties.map((property) => (
                  <SelectItem key={property.id} value={property.id}>
                    {property.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </Field>
        ) : (
          <Field className="w-full sm:w-64">
            <FieldLabel>Properties</FieldLabel>
            <Select<string, true>
              multiple
              items={propertyItems}
              value={propertyIds}
              onValueChange={changePropertyIds}
            >
              <SelectTrigger size="sm">
                <SelectValue placeholder="All properties" />
              </SelectTrigger>
              <SelectContent>
                {properties.map((property) => (
                  <SelectItem key={property.id} value={property.id}>
                    {property.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </Field>
        )}

        <Field className="w-full sm:w-44">
          <FieldLabel>Source</FieldLabel>
          <Select<string, true>
            multiple
            items={SOURCE_OPTIONS}
            value={sources}
            onValueChange={changeSources}
          >
            <SelectTrigger size="sm">
              <SelectValue placeholder="All sources" />
            </SelectTrigger>
            <SelectContent>
              {SOURCE_ITEMS.map((item) => (
                <SelectItem key={item.value} value={item.value}>
                  {item.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>

        <div className="ml-auto flex flex-wrap items-center gap-2">
          <CalendarLegend />
          {canManage ? (
            <>
              <Button variant="ghost" size="sm" onClick={onBlockDates}>
                Block dates
              </Button>
              <ButtonLink as={Link} href="/reservations/new" size="sm">
                New reservation
              </ButtonLink>
            </>
          ) : null}
        </div>
      </div>
    </div>
  );
}

function presetsFor(today: string): DateRangePreset[] {
  const nextMonth = monthStart(addDays(monthStart(today), 32));
  return [
    { label: "2 weeks", value: { from: today, to: addDays(today, 14) } },
    { label: "Month", value: { from: monthStart(today), to: nextMonth } },
    { label: "Next 30 days", value: { from: today, to: addDays(today, 30) } },
  ];
}
