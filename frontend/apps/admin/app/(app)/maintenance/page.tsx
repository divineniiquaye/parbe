import type { Metadata } from "next";
import Link from "next/link";

import {
  BILLS_FORBIDDEN_MESSAGE,
  BillsTab,
  canDeleteExpense,
  canSeeBills,
  parseExpenseView,
} from "@/features/expenses";
import { type MaintenanceTab, MaintenanceTabs } from "@/features/maintenance";
import { listMembers, listTickets } from "@/features/maintenance/server";
import { listProperties } from "@/features/properties";
import { FilterForm, PageHeader } from "@/features/shell";
import { formatInstant, todayIn } from "@/lib/dates";
import { formatMoney } from "@/lib/money";
import { getOrg, getOrgContext, type OrgContext } from "@/lib/org";
import { canManage } from "@/lib/roles";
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
import { ticketPriorityValues, ticketStatusValues, uuid } from "@superhost/validation";

export const metadata: Metadata = { title: "Maintenance & bills" };

const TAB_HREFS: Record<MaintenanceTab, string> = {
  tickets: "/maintenance",
  bills: "/maintenance?tab=bills",
};

type Search = Record<string, string | string[] | undefined>;

function first(value: string | string[] | undefined): string | undefined {
  return Array.isArray(value) ? value[0] : value;
}

const STATUSES: readonly string[] = ticketStatusValues;
const PRIORITIES: readonly string[] = ticketPriorityValues;

const FILTER_GRID =
  "mb-6 grid gap-3 rounded-card-sm bg-paper p-4 sm:grid-cols-2 2xl:grid-cols-[repeat(4,minmax(0,1fr))_auto] 2xl:items-end";

// Constant elements: react-perf (jsx-no-jsx-as-prop) flags JSX built inside the render.
const NEW_TICKET = (
  <ButtonLink as={Link} href="/maintenance/new" size="sm">
    New ticket
  </ButtonLink>
);
const OPEN_A_TICKET = (
  <ButtonLink as={Link} href="/maintenance/new" size="sm">
    Open a ticket
  </ButtonLink>
);
const FORBIDDEN_BILLS = <EmptyState label="No access">{BILLS_FORBIDDEN_MESSAGE}</EmptyState>;

export default async function MaintenancePage({ searchParams }: { searchParams: Promise<Search> }) {
  const [context, org, raw] = await Promise.all([getOrgContext(), getOrg(), searchParams]);
  const bills = canSeeBills(context.role);
  const tab: MaintenanceTab = first(raw.tab) === "bills" ? "bills" : "tickets";
  const tabBar = bills ? <MaintenanceTabs value={tab} hrefs={TAB_HREFS} /> : null;

  if (tab === "bills") {
    if (!bills) {
      return (
        <>
          <PageHeader title="Maintenance & bills" />
          {FORBIDDEN_BILLS}
        </>
      );
    }
    const today = todayIn(org.timezone);
    const [properties, openTickets] = await Promise.all([
      listProperties(false),
      listTickets({ open: true }),
    ]);
    const view = parseExpenseView(
      raw,
      today,
      properties.data.map((property) => property.id),
    );
    return (
      <>
        <PageHeader title="Maintenance & bills" />
        {tabBar}
        <BillsTab
          view={view}
          cursor={first(raw.cursor) || undefined}
          properties={properties.data}
          tickets={openTickets.data}
          defaultCurrency={org.defaultCurrency}
          today={today}
          canDelete={canDeleteExpense(context.role)}
        />
      </>
    );
  }

  return (
    <>
      <PageHeader title="Maintenance & bills" actions={NEW_TICKET} />
      {tabBar}
      <TicketsPanel raw={raw} context={context} timeZone={org.timezone} />
    </>
  );
}

async function TicketsPanel({
  raw,
  context,
  timeZone,
}: {
  raw: Search;
  context: OrgContext;
  timeZone: string;
}) {
  const manager = canManage(context.role);
  const filters = {
    status: STATUSES.includes(first(raw.status) ?? "") ? first(raw.status) : undefined,
    priority: PRIORITIES.includes(first(raw.priority) ?? "") ? first(raw.priority) : undefined,
    propertyId: uuid.safeParse(first(raw.propertyId)).success ? first(raw.propertyId) : undefined,
    assignee:
      first(raw.assignee) === "me" ||
      first(raw.assignee) === "unassigned" ||
      (manager && uuid.safeParse(first(raw.assignee)).success)
        ? first(raw.assignee)
        : undefined,
    open: first(raw.open) === "true" ? true : undefined,
    cursor: first(raw.cursor) || undefined,
  };

  const [page, properties, members] = await Promise.all([
    listTickets(filters),
    listProperties(false),
    manager ? listMembers() : Promise.resolve([]),
  ]);

  const keep = new URLSearchParams();
  for (const [key, value] of Object.entries({ ...filters, cursor: undefined })) {
    if (value !== undefined && value !== "") keep.set(key, String(value));
  }
  const nextHref = page.nextCursor
    ? `/maintenance?${keep.toString()}${keep.size ? "&" : ""}cursor=${encodeURIComponent(page.nextCursor)}`
    : null;

  return (
    <>
      <FilterForm query={keep.toString()} className={FILTER_GRID}>
        <Field>
          <FieldLabel>Status</FieldLabel>
          <Select name="status" items={STATUS_CHOICES} defaultValue={filters.status ?? ""}>
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="">Any status</SelectItem>
              {ticketStatusValues.map((status) => (
                <SelectItem key={status} value={status}>
                  {status.replaceAll("_", " ")}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <Field>
          <FieldLabel>Priority</FieldLabel>
          <Select name="priority" items={PRIORITY_CHOICES} defaultValue={filters.priority ?? ""}>
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="">Any priority</SelectItem>
              {ticketPriorityValues.map((priority) => (
                <SelectItem key={priority} value={priority}>
                  {priority}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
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
        <Field>
          <FieldLabel>Assignee</FieldLabel>
          <Select
            name="assignee"
            items={assigneeChoices(members)}
            defaultValue={filters.assignee ?? ""}
          >
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="">Anyone</SelectItem>
              <SelectItem value="me">Assigned to me</SelectItem>
              <SelectItem value="unassigned">Unassigned</SelectItem>
              {members.map((member) => (
                <SelectItem key={member.userId} value={member.userId}>
                  {member.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <div className="flex flex-wrap items-center gap-3">
          <label className="inline-flex min-h-11 items-center gap-2 font-sans text-body-sm font-medium text-ink">
            <input
              type="checkbox"
              name="open"
              value="true"
              defaultChecked={filters.open === true}
              className="size-5 accent-ink"
            />
            Open only
          </label>
          <button
            type="submit"
            className="inline-flex min-h-11 cursor-pointer items-center rounded-btn bg-terracotta px-6 py-4 font-sans text-body font-medium text-ink hover:bg-clay hover:text-paper"
          >
            Apply
          </button>
          <Link
            href="/maintenance"
            data-filter-clear
            className="inline-flex min-h-11 items-center px-2 font-sans text-body-sm font-medium text-ink underline underline-offset-4"
          >
            Clear
          </Link>
        </div>
      </FilterForm>

      {page.data.length === 0 ? (
        <EmptyState label="No tickets" action={OPEN_A_TICKET}>
          No tickets match these filters. Open one when something needs fixing, or clear the
          filters.
        </EmptyState>
      ) : (
        <>
          <Table label="Tickets">
            <THead>
              <TRow>
                <TCell header className="xl:w-full">
                  Ticket
                </TCell>
                <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                  Priority
                </TCell>
                <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                  Status
                </TCell>
                <TCell header>Assignee</TCell>
              </TRow>
            </THead>
            <tbody>
              {page.data.map((ticket) => (
                <TRow key={ticket.id}>
                  <TCell label="Ticket" className="xl:w-full">
                    <Link
                      href={`/maintenance/${ticket.id}`}
                      className="block min-h-11 py-2 font-medium text-ink underline-offset-4 hover:underline"
                    >
                      {ticket.title}
                    </Link>
                    <MonoLabel>
                      {ticket.property.name} · {formatInstant(ticket.createdAt, timeZone)}
                      {ticket.costMinor !== null && ticket.costCurrency
                        ? ` · ${formatMoney(ticket.costMinor, ticket.costCurrency)}`
                        : ""}
                    </MonoLabel>
                  </TCell>
                  <TCell label="Priority" className="xl:w-[1%] xl:whitespace-nowrap">
                    <StatusPill domain="ticket.priority" status={ticket.priority} />
                  </TCell>
                  <TCell label="Status" className="xl:w-[1%] xl:whitespace-nowrap">
                    <StatusPill domain="ticket.status" status={ticket.status} />
                  </TCell>
                  <TCell label="Assignee">{ticket.assignee?.name ?? "Unassigned"}</TCell>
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

const STATUS_CHOICES = [
  { value: "", label: "Any status" },
  ...ticketStatusValues.map((status) => ({ value: status, label: status.replaceAll("_", " ") })),
];

const PRIORITY_CHOICES = [
  { value: "", label: "Any priority" },
  ...ticketPriorityValues.map((priority) => ({ value: priority, label: priority })),
];

function propertyChoices(properties: { id: string; name: string }[]) {
  return [
    { value: "", label: "All properties" },
    ...properties.map((property) => ({ value: property.id, label: property.name })),
  ];
}

function assigneeChoices(members: { userId: string; name: string }[]) {
  return [
    { value: "", label: "Anyone" },
    { value: "me", label: "Assigned to me" },
    { value: "unassigned", label: "Unassigned" },
    ...members.map((member) => ({ value: member.userId, label: member.name })),
  ];
}
