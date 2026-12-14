import type { Metadata } from "next";

import { Board, CreateTaskDialog } from "@/features/cleaning";
import { listCleaners, listCleaningTasks } from "@/features/cleaning/server";
import { listProperties } from "@/features/properties";
import { FilterDateRange, FilterForm, ForbiddenState, PageHeader } from "@/features/shell";
import { addDays, isIsoDate, todayIn } from "@/lib/dates";
import { getOrg, getOrgContext } from "@/lib/org";
import { canManage, canSeeCleaning } from "@/lib/roles";
import {
  Field,
  FieldLabel,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@superhost/ui";
import { uuid } from "@superhost/validation";

type Cleaner = Awaited<ReturnType<typeof listCleaners>>[number];

export const metadata: Metadata = { title: "Cleaning" };

// Constant filter wiring: the picker's hidden inputs use these keys, and the captions never change.
const WINDOW_NAMES = { from: "from", to: "to" };
const WINDOW_HALVES = { from: "From", to: "To" };
const FILTER_GRID =
  "mb-6 grid gap-3 rounded-card-sm bg-paper p-4 sm:grid-cols-2 xl:grid-cols-[repeat(3,minmax(0,1fr))_auto] xl:items-end";

function toPropertyOptions(properties: { id: string; name: string }[]) {
  return properties.map((property) => ({ id: property.id, name: property.name }));
}

function toCleanerOptions(cleaners: Cleaner[]) {
  return cleaners.map((cleaner) => ({ userId: cleaner.userId, name: cleaner.name }));
}

function createTaskAction({
  properties,
  cleaners,
  defaultDate,
}: {
  properties: { id: string; name: string }[];
  cleaners: Cleaner[];
  defaultDate: string;
}) {
  return (
    <CreateTaskDialog
      properties={toPropertyOptions(properties)}
      cleaners={toCleanerOptions(cleaners)}
      defaultDate={defaultDate}
    />
  );
}

export default async function CleaningPage({
  searchParams,
}: {
  searchParams: Promise<{ from?: string; to?: string; propertyId?: string; assignee?: string }>;
}) {
  const context = await getOrgContext();
  if (!canSeeCleaning(context.role)) {
    return (
      <>
        <PageHeader title="Cleaning" />
        <ForbiddenState what="cleaning" />
      </>
    );
  }
  const org = await getOrg();
  const manager = canManage(context.role);
  const raw = await searchParams;
  const today = todayIn(org.timezone);
  const from = isIsoDate(raw.from) ? raw.from : today;
  const to = isIsoDate(raw.to) && raw.to > from ? raw.to : addDays(from, 8);
  const assignee =
    raw.assignee === "me" || raw.assignee === "unassigned" || uuid.safeParse(raw.assignee).success
      ? raw.assignee
      : undefined;
  const propertyId = raw.propertyId || undefined;

  const [tasks, properties, cleaners] = await Promise.all([
    listCleaningTasks({ from, to, propertyId, assignee }),
    listProperties(false),
    manager ? listCleaners() : Promise.resolve([]),
  ]);

  return (
    <>
      <PageHeader
        title="Cleaning"
        actions={
          manager && properties.data.length > 0
            ? createTaskAction({ properties: properties.data, cleaners, defaultDate: from })
            : null
        }
      />

      <FilterForm
        query={`${from}|${to}|${propertyId ?? ""}|${assignee ?? ""}`}
        className={FILTER_GRID}
      >
        <Field>
          <FieldLabel htmlFor="cleaning-window">Dates</FieldLabel>
          <FilterDateRange
            id="cleaning-window"
            label="Cleaning dates"
            names={WINDOW_NAMES}
            halves={WINDOW_HALVES}
            value={windowOf(from, to)}
          />
        </Field>
        <Field>
          <FieldLabel>Property</FieldLabel>
          <Select
            name="propertyId"
            items={propertyChoices(properties.data)}
            defaultValue={propertyId ?? ""}
          >
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="">All properties</SelectItem>
              {properties.data.map((property) => (
                <SelectItem key={property.id} value={property.id}>
                  {property.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        {manager ? (
          <Field>
            <FieldLabel>Cleaner</FieldLabel>
            <Select name="assignee" items={cleanerChoices(cleaners)} defaultValue={assignee ?? ""}>
              <SelectTrigger>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="">Anyone</SelectItem>
                <SelectItem value="unassigned">Unassigned</SelectItem>
                {cleaners.map((cleaner) => (
                  <SelectItem key={cleaner.userId} value={cleaner.userId}>
                    {cleaner.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </Field>
        ) : null}
        <button
          type="submit"
          className="inline-flex min-h-11 cursor-pointer items-center justify-center rounded-btn bg-terracotta px-6 py-4 font-sans text-body font-medium text-ink hover:bg-clay hover:text-paper"
        >
          Apply
        </button>
      </FilterForm>

      <Board tasks={tasks} />
    </>
  );
}

function windowOf(from: string, to: string) {
  return { from, to };
}

function propertyChoices(properties: { id: string; name: string }[]) {
  return [
    { value: "", label: "All properties" },
    ...properties.map((property) => ({ value: property.id, label: property.name })),
  ];
}

function cleanerChoices(cleaners: Cleaner[]) {
  return [
    { value: "", label: "Anyone" },
    { value: "unassigned", label: "Unassigned" },
    ...cleaners.map((cleaner) => ({ value: cleaner.userId, label: cleaner.name })),
  ];
}
