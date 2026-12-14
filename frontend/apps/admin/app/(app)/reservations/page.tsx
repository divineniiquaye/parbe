import type { Metadata } from "next";
import Link from "next/link";

import { listProperties } from "@/features/properties";
import { HoldCountdown, ReservationsTabs } from "@/features/reservations";
import { listReservations } from "@/features/reservations/server";
import { FilterDateRange, FilterForm, ForbiddenState, PageHeader } from "@/features/shell";
import { formatDate, isIsoDate } from "@/lib/dates";
import { getOrgContext } from "@/lib/org";
import { canManage, canOperateStays } from "@/lib/roles";
import {
  ButtonLink,
  EmptyState,
  Field,
  FieldLabel,
  MonoLabel,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  StatusPill,
  Table,
  TCell,
  THead,
  TRow,
} from "@superhost/ui";

export const metadata: Metadata = { title: "Reservations" };

const STATUSES = ["tentative", "confirmed", "checked_in", "checked_out", "cancelled"] as const;

// Constant filter wiring: the picker's hidden inputs use these keys, and the labels never change.
const OVERLAP_NAMES = { from: "from", to: "to" };
const OVERLAP_HALVES = { from: "From", to: "To" };
// Explicit minmax(0, 1fr) columns on every width: a long property name must not widen a phone column.
const FILTER_GRID =
  "mb-6 grid grid-cols-[minmax(0,1fr)] gap-3 rounded-card-sm bg-paper p-4 sm:grid-cols-[repeat(2,minmax(0,1fr))] xl:grid-cols-[repeat(3,minmax(0,1fr))_auto] xl:items-end";
const REQUEST_FILTER_GRID =
  "mb-6 grid grid-cols-[minmax(0,1fr)] gap-3 rounded-card-sm bg-paper p-4 sm:grid-cols-[repeat(2,minmax(0,1fr))] xl:grid-cols-[minmax(0,1fr)_auto] xl:items-end";

// Constant elements: react-perf (jsx-no-jsx-as-prop) flags JSX built inside the render.
const NEW_RESERVATION = (
  <ButtonLink as={Link} href="/reservations/new" size="sm">
    New reservation
  </ButtonLink>
);
const ADD_A_STAY = (
  <ButtonLink as={Link} href="/reservations/new" size="sm">
    Add a stay
  </ButtonLink>
);
const ALL_STAYS = (
  <ButtonLink as={Link} href="/reservations" variant="ghost" size="sm">
    All stays
  </ButtonLink>
);

interface ReservationSearch {
  propertyId?: string;
  status?: string;
  from?: string;
  to?: string;
  cursor?: string;
  tab?: string;
}

export default async function ReservationsPage({
  searchParams,
}: {
  searchParams: Promise<ReservationSearch>;
}) {
  const context = await getOrgContext();
  if (!canOperateStays(context.role)) {
    return (
      <>
        <PageHeader title="Reservations" />
        <ForbiddenState what="reservations" />
      </>
    );
  }
  const manager = canManage(context.role);

  const raw = await searchParams;
  const tab = raw.tab === "requests" ? "requests" : "all";
  const filters = {
    propertyId: raw.propertyId || undefined,
    status: STATUSES.includes(raw.status as (typeof STATUSES)[number]) ? raw.status : undefined,
    from: isIsoDate(raw.from) ? raw.from : undefined,
    to: isIsoDate(raw.to) ? raw.to : undefined,
    cursor: raw.cursor || undefined,
  };

  // The badge needs the live requests on both tabs; on the Requests tab that first page is also
  // the table unless a cursor asks for a later page.
  const requestBadge = listReservations({ propertyId: filters.propertyId, requests: true });
  const [badge, page, properties] = await Promise.all([
    requestBadge,
    tab === "requests"
      ? filters.cursor
        ? listReservations({
            propertyId: filters.propertyId,
            requests: true,
            cursor: filters.cursor,
          })
        : requestBadge
      : listReservations(filters),
    listProperties(false),
  ]);

  const applied = {
    propertyId: filters.propertyId,
    status: filters.status,
    from: filters.from,
    to: filters.to,
  };
  const keep = tab === "requests" ? { tab, propertyId: filters.propertyId } : applied;
  const nextHref = page.nextCursor ? reservationsHref({ ...keep, cursor: page.nextCursor }) : null;

  return (
    <>
      <PageHeader title="Reservations" actions={manager ? NEW_RESERVATION : null} />

      <ReservationsTabs
        value={tab}
        allHref={reservationsHref(applied)}
        requestsHref={reservationsHref({ tab: "requests", propertyId: filters.propertyId })}
        requestsCount={badge.data.length}
        requestsMore={badge.nextCursor !== null}
      />

      <FilterForm
        query={tab === "requests" ? queryOf(keep) : queryOf(applied)}
        className={tab === "requests" ? REQUEST_FILTER_GRID : FILTER_GRID}
      >
        {tab === "requests" ? <input type="hidden" name="tab" value="requests" /> : null}
        <Field>
          <FieldLabel>Property</FieldLabel>
          <Select
            name="propertyId"
            items={propertyChoices(properties.data)}
            defaultValue={filters.propertyId ?? ""}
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
        {tab === "all" ? (
          <>
            <Field>
              <FieldLabel>Status</FieldLabel>
              <Select name="status" items={statusChoices()} defaultValue={filters.status ?? ""}>
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="">Any status</SelectItem>
                  {STATUSES.map((status) => (
                    <SelectItem key={status} value={status}>
                      {status.replaceAll("_", " ")}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </Field>
            <Field>
              <FieldLabel htmlFor="reservations-overlap">Overlapping dates</FieldLabel>
              <FilterDateRange
                id="reservations-overlap"
                label="Overlapping dates"
                names={OVERLAP_NAMES}
                halves={OVERLAP_HALVES}
                value={overlapOf(filters.from, filters.to)}
              />
            </Field>
          </>
        ) : null}
        <div className="flex gap-3">
          <button
            type="submit"
            className="inline-flex min-h-11 cursor-pointer items-center rounded-btn bg-terracotta px-6 py-4 font-sans text-body font-medium text-ink hover:bg-clay hover:text-paper"
          >
            Apply
          </button>
          <Link
            href={tab === "requests" ? "/reservations?tab=requests" : "/reservations"}
            data-filter-clear
            className="inline-flex min-h-11 items-center px-2 font-sans text-body-sm font-medium text-ink underline underline-offset-4"
          >
            Clear
          </Link>
        </div>
      </FilterForm>

      {page.data.length === 0 ? (
        tab === "requests" ? (
          <EmptyState label="No requests waiting" action={ALL_STAYS}>
            Website requests appear here until you confirm or decline them. Nothing is waiting now.
          </EmptyState>
        ) : (
          <EmptyState label="No stays" action={manager ? ADD_A_STAY : null}>
            {manager
              ? "No stays match these filters. Add one, or clear the filters."
              : "No stays match these filters. Clear the filters to see more."}
          </EmptyState>
        )
      ) : (
        <>
          <Table label={tab === "requests" ? "Booking requests" : "Reservations"}>
            <THead>
              <TRow>
                <TCell header className="xl:w-full">
                  Guest
                </TCell>
                {tab === "requests" ? (
                  <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                    Ref
                  </TCell>
                ) : null}
                <TCell header className="md:hidden xl:table-cell xl:w-[1%] xl:whitespace-nowrap">
                  Property
                </TCell>
                <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                  Dates
                </TCell>
                {tab === "requests" ? (
                  <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                    Hold
                  </TCell>
                ) : null}
                <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                  Status
                </TCell>
              </TRow>
            </THead>
            <tbody>
              {page.data.map((stay) => (
                <TRow key={stay.id}>
                  <TCell label="Guest" className="py-0 xl:w-full">
                    <div className="flex flex-wrap items-center gap-x-2">
                      <Link
                        href={`/reservations/${stay.id}`}
                        className="inline-flex min-h-11 min-w-11 items-center font-medium text-ink underline-offset-4 hover:underline"
                      >
                        {stay.guestName}
                      </Link>
                      <MonoLabel>
                        {stay.channel} · {stay.guestCount} guests
                        {stay.source === "ical" ? " · iCal" : ""}
                      </MonoLabel>
                      {/* Between md and xl the Property column is hidden, so its name shows here. */}
                      <MonoLabel className="hidden md:block xl:hidden">
                        {stay.propertyName}
                      </MonoLabel>
                    </div>
                  </TCell>
                  {tab === "requests" ? (
                    <TCell label="Ref" className="font-mono xl:w-[1%] xl:whitespace-nowrap">
                      {stay.bookingRef ?? "—"}
                    </TCell>
                  ) : null}
                  <TCell
                    label="Property"
                    className="md:hidden xl:table-cell xl:w-[1%] xl:whitespace-nowrap"
                  >
                    {stay.propertyName}
                  </TCell>
                  <TCell label="Dates" className="font-mono xl:w-[1%] xl:whitespace-nowrap">
                    {stay.sameDay ? (
                      <>
                        <span className="xl:whitespace-nowrap">{formatDate(stay.checkIn)}</span>
                        {stay.startTime && stay.endTime
                          ? ` · ${stay.startTime}–${stay.endTime}`
                          : ""}
                      </>
                    ) : (
                      <>
                        <span className="xl:whitespace-nowrap">{formatDate(stay.checkIn)}</span> to{" "}
                        <span className="xl:whitespace-nowrap">{formatDate(stay.checkOut)}</span> ·{" "}
                        {stay.nights}n
                      </>
                    )}
                  </TCell>
                  {tab === "requests" ? (
                    <TCell label="Hold" className="xl:w-[1%] xl:whitespace-nowrap">
                      <HoldCountdown holdExpiresAt={stay.holdExpiresAt} />
                    </TCell>
                  ) : null}
                  <TCell label="Status" className="xl:w-[1%] xl:whitespace-nowrap">
                    <div className="flex flex-wrap items-center gap-2">
                      <StatusPill
                        domain="reservation.status"
                        status={stay.status}
                        source={stay.source}
                      />
                      <StatusPill domain="calendar.source" status={stay.source} />
                    </div>
                  </TCell>
                </TRow>
              ))}
            </tbody>
          </Table>
          {nextHref ? (
            <div className="mt-6 flex justify-end">
              <ButtonLink as={Link} href={nextHref} variant="ghost" size="sm">
                Next page
              </ButtonLink>
            </div>
          ) : null}
        </>
      )}
    </>
  );
}

function reservationsHref(values: Record<string, string | undefined>): string {
  const query = queryOf(values);
  return query ? `/reservations?${query}` : "/reservations";
}

function queryOf(values: Record<string, string | undefined>): string {
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(values)) {
    if (value) query.set(key, value);
  }
  return query.toString();
}

function propertyChoices(properties: { id: string; name: string }[]) {
  return [
    { value: "", label: "All properties" },
    ...properties.map((property) => ({ value: property.id, label: property.name })),
  ];
}

function statusChoices() {
  return [
    { value: "", label: "Any status" },
    ...STATUSES.map((status) => ({ value: status, label: status.replaceAll("_", " ") })),
  ];
}

function overlapOf(from: string | undefined, to: string | undefined) {
  return from && to ? { from, to } : null;
}
