"use client";

import Link from "next/link";
import { useMemo, useState } from "react";

import { FilterForm } from "@/features/shell";
import {
  buttonClass,
  Combobox,
  ComboboxContent,
  ComboboxInput,
  ComboboxItem,
  DateRangePicker,
  type DateRangeValue,
  Field,
  FieldLabel,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@superhost/ui";
import {
  notificationChannelValues,
  type NotificationEvent,
  notificationEventValues,
  notificationLogProviderValues,
  notificationStatusValues,
} from "@superhost/validation";

import {
  CHANNEL_LABEL,
  EVENT_LABEL,
  LOG_PRESETS,
  type LogFilters,
  logHref,
  logPresetRange,
  PROVIDER_LABEL,
  STATUS_PILL,
} from "../delivery-log";

const NO_VALUE = "";
const DATE_NAMES = { from: "from", to: "to" };
const DATE_LABELS = { from: "From", to: "To" };
const CHANNEL_CHOICES = [
  { value: NO_VALUE, label: "All channels" },
  ...notificationChannelValues.map((value) => ({ value, label: CHANNEL_LABEL[value] })),
];
const STATUS_CHOICES = [
  { value: NO_VALUE, label: "Any status" },
  ...notificationStatusValues.map((value) => ({ value, label: STATUS_PILL[value].label })),
];
const PROVIDER_CHOICES = [
  { value: NO_VALUE, label: "All providers" },
  ...notificationLogProviderValues.map((value) => ({ value, label: PROVIDER_LABEL[value] })),
];
const EVENT_ITEMS: string[] = [NO_VALUE, ...notificationEventValues];

function eventLabel(value: string): string {
  return value === NO_VALUE ? "All events" : EVENT_LABEL[value as NotificationEvent];
}

export function LogFilterForm({ filters, today }: { filters: LogFilters; today: string }) {
  const tableHref = logHref({});
  return (
    <FilterForm
      query={JSON.stringify(filters)}
      className="grid min-w-0 gap-3 rounded-card-sm bg-paper p-4 sm:grid-cols-2 xl:grid-cols-[repeat(4,minmax(0,1fr))_auto] xl:items-end"
    >
      {/* A GET form replaces the query, so the tab travels with the filters. */}
      <input type="hidden" name="tab" value="delivery-log" />
      <FilterSelect
        name="channel"
        label="Channel"
        choices={CHANNEL_CHOICES}
        value={filters.channel ?? NO_VALUE}
      />
      <FilterSelect
        name="status"
        label="Status"
        choices={STATUS_CHOICES}
        value={filters.status ?? NO_VALUE}
      />
      <FilterSelect
        name="provider"
        label="Provider"
        choices={PROVIDER_CHOICES}
        value={filters.provider ?? NO_VALUE}
      />
      <EventField value={filters.event ?? NO_VALUE} />
      <LogDateRange today={today} from={filters.from} to={filters.to} />
      <div className="flex flex-wrap gap-3">
        <button type="submit" className={buttonClass({ size: "sm" })}>
          Apply
        </button>
        <Link
          href={tableHref}
          data-filter-clear
          className="inline-flex min-h-11 items-center px-2 font-sans text-body-sm font-medium text-ink underline underline-offset-4"
        >
          Clear
        </Link>
      </div>
    </FilterForm>
  );
}

function FilterSelect({
  name,
  label,
  choices,
  value,
}: {
  name: string;
  label: string;
  choices: { value: string; label: string }[];
  value: string;
}) {
  return (
    <Field>
      <FieldLabel>{label}</FieldLabel>
      <Select name={name} items={choices} defaultValue={value}>
        <SelectTrigger>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {choices.map((choice) => (
            <SelectItem key={choice.value || "all"} value={choice.value}>
              {choice.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Field>
  );
}

function EventField({ value }: { value: string }) {
  return (
    <Field>
      <FieldLabel>Event</FieldLabel>
      <Combobox
        items={EVENT_ITEMS}
        name="event"
        defaultValue={value}
        itemToStringLabel={eventLabel}
      >
        <ComboboxInput placeholder="All events" autoComplete="off" />
        <ComboboxContent emptyText="No events match">
          {(item: string) => (
            <ComboboxItem key={item || "all"} value={item}>
              {eventLabel(item)}
            </ComboboxItem>
          )}
        </ComboboxContent>
      </Combobox>
    </Field>
  );
}

function LogDateRange({ today, from, to }: { today: string; from?: string; to?: string }) {
  const [range, setRange] = useState<DateRangeValue | null>(from && to ? { from, to } : null);
  const presets = useMemo(
    () =>
      LOG_PRESETS.map((preset) => ({
        label: preset.label,
        value: logPresetRange(preset.days, today),
      })),
    [today],
  );
  return (
    <DateRangePicker
      id="log-dates"
      label="Message dates"
      names={DATE_NAMES}
      labels={DATE_LABELS}
      value={range}
      onChange={setRange}
      presets={presets}
      minNights={1}
      maxNights={400}
    />
  );
}
