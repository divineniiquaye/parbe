import { Search } from "lucide-react";
import type { Metadata } from "next";
import Link from "next/link";

import { ContactValue, formatSeenOn, type GuestSummary } from "@/features/guests";
import { type GuestFilters, listGuests } from "@/features/guests/server";
import { FilterForm, ForbiddenState, PageHeader } from "@/features/shell";
import { getOrg, getOrgContext } from "@/lib/org";
import { canSeeGuests } from "@/lib/roles";
import {
  Button,
  ButtonLink,
  EmptyState,
  Field,
  FieldLabel,
  Input,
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

export const metadata: Metadata = { title: "Guests" };

const STATUS_CHOICES = [
  { value: "", label: "All" },
  { value: "active", label: "Active" },
  { value: "restricted", label: "Restricted" },
];

const SORT_CHOICES = [
  { value: "last_seen", label: "Last seen" },
  { value: "bookings", label: "Bookings" },
  { value: "spend", label: "Spend" },
];

const FILTER_GRID =
  "mb-6 grid grid-cols-[minmax(0,1fr)] gap-3 rounded-card-sm bg-paper p-4 sm:grid-cols-[repeat(2,minmax(0,1fr))] xl:grid-cols-[minmax(0,2fr)_repeat(2,minmax(0,1fr))_auto] xl:items-end";

// Constant elements: react-perf (jsx-no-jsx-as-prop) flags JSX built inside the render.
const CLEAR_FILTERS = (
  <ButtonLink as={Link} href="/guests" variant="ghost" size="sm">
    Clear filters
  </ButtonLink>
);

function first(value: string | string[] | undefined): string | undefined {
  return Array.isArray(value) ? value[0] : value;
}

function parseFilters(raw: Record<string, string | string[] | undefined>): GuestFilters {
  const query = (first(raw.q) ?? "").trim();
  const status = first(raw.status);
  const sort = first(raw.sort);
  const cursor = first(raw.cursor);
  return {
    q: query.length > 0 && query.length <= 120 ? query : undefined,
    status: status === "active" || status === "restricted" ? status : undefined,
    sort: sort === "bookings" || sort === "spend" ? sort : undefined,
    cursor: cursor || undefined,
  };
}

function appliedQuery(filters: GuestFilters): string {
  const query = new URLSearchParams();
  if (filters.q) query.set("q", filters.q);
  if (filters.status) query.set("status", filters.status);
  if (filters.sort) query.set("sort", filters.sort);
  return query.toString();
}

function GuestContactCell({ guest }: { guest: GuestSummary }) {
  if (!guest.email && !guest.phone) return <span className="text-slate">—</span>;
  return (
    <div className="flex flex-col gap-1">
      {guest.email ? <ContactValue value={guest.email} verified={guest.emailVerified} /> : null}
      {guest.phone ? <ContactValue value={guest.phone} verified={guest.phoneVerified} /> : null}
    </div>
  );
}

function GuestRow({ guest, timeZone }: { guest: GuestSummary; timeZone: string }) {
  return (
    <TRow>
      <TCell label="Guest" className="py-0 xl:w-full">
        <div className="flex flex-col gap-1">
          <Link
            href={`/guests/${guest.id}`}
            className="inline-flex min-h-11 items-center font-medium text-ink underline-offset-4 hover:underline"
          >
            {guest.name}
          </Link>
          <MonoLabel>{guest.kind === "registered" ? "Registered" : "Contact"}</MonoLabel>
        </div>
      </TCell>
      <TCell label="Contact">
        <GuestContactCell guest={guest} />
      </TCell>
      <TCell label="Bookings" className="font-mono xl:w-[1%] xl:whitespace-nowrap">
        {guest.bookings}
      </TCell>
      <TCell label="Stays" className="font-mono xl:w-[1%] xl:whitespace-nowrap">
        {guest.completedStays}
      </TCell>
      <TCell label="Last seen" className="font-mono xl:w-[1%] xl:whitespace-nowrap">
        {formatSeenOn(guest.lastSeenAt, timeZone)}
      </TCell>
      <TCell label="Likelihood" className="xl:w-[1%] xl:whitespace-nowrap">
        <StatusPill
          domain="guest.likelihood"
          status={guest.likelihood.level}
          className="flex-nowrap"
        />
      </TCell>
      <TCell label="Restriction" className="xl:w-[1%] xl:whitespace-nowrap">
        <StatusPill domain="guest.restriction" status={guest.restriction?.kind ?? "none"} />
      </TCell>
    </TRow>
  );
}

export default async function GuestsPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const context = await getOrgContext();
  if (!canSeeGuests(context.role)) {
    return (
      <>
        <PageHeader title="Guests" />
        <ForbiddenState what="guests" />
      </>
    );
  }

  const [org, raw] = await Promise.all([getOrg(), searchParams]);
  const filters = parseFilters(raw);
  const page = await listGuests(filters);
  const applied = appliedQuery(filters);
  const nextHref = page.nextCursor
    ? `/guests?${applied}${applied ? "&" : ""}cursor=${encodeURIComponent(page.nextCursor)}`
    : null;
  const filtered = Boolean(filters.q || filters.status || filters.sort);

  return (
    <>
      <PageHeader title="Guests" />

      <FilterForm query={applied} className={FILTER_GRID}>
        <Field>
          <FieldLabel htmlFor="guest-search">Search</FieldLabel>
          <div className="relative">
            <Search
              aria-hidden="true"
              size={18}
              strokeWidth={1.5}
              className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-taupe"
            />
            <Input
              id="guest-search"
              type="search"
              name="q"
              defaultValue={filters.q ?? ""}
              maxLength={120}
              placeholder="Name, email or phone"
              className="pl-10"
            />
          </div>
        </Field>
        <Field>
          <FieldLabel>Status</FieldLabel>
          <Select name="status" items={STATUS_CHOICES} defaultValue={filters.status ?? ""}>
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {STATUS_CHOICES.map((choice) => (
                <SelectItem key={choice.value || "all"} value={choice.value}>
                  {choice.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <Field>
          <FieldLabel>Sort</FieldLabel>
          <Select name="sort" items={SORT_CHOICES} defaultValue={filters.sort ?? "last_seen"}>
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {SORT_CHOICES.map((choice) => (
                <SelectItem key={choice.value} value={choice.value}>
                  {choice.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <div className="flex flex-wrap items-center gap-3">
          <Button type="submit" size="sm">
            Apply
          </Button>
          <Link
            href="/guests"
            data-filter-clear
            className="inline-flex min-h-11 items-center px-2 font-sans text-body-sm font-medium text-ink underline underline-offset-4"
          >
            Clear
          </Link>
        </div>
      </FilterForm>

      {page.data.length === 0 ? (
        <EmptyState
          label={filtered ? "No guests found" : "No guests yet"}
          action={filtered ? CLEAR_FILTERS : null}
        >
          {filtered
            ? "No guests match this search and filter. Try another name, email or phone number."
            : "Guests appear here after their first booking request or sign-up."}
        </EmptyState>
      ) : (
        <>
          <Table label="Guests">
            <THead>
              <TRow>
                <TCell header className="xl:w-full">
                  Guest
                </TCell>
                <TCell header>Contact</TCell>
                <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                  Bookings
                </TCell>
                <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                  Stays
                </TCell>
                <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                  Last seen
                </TCell>
                <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                  Likelihood
                </TCell>
                <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                  Restriction
                </TCell>
              </TRow>
            </THead>
            <tbody>
              {page.data.map((guest) => (
                <GuestRow key={guest.id} guest={guest} timeZone={org.timezone} />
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
