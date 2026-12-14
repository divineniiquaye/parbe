import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";

import { canWriteExpenses, createExpenseAction, ExpenseDialog } from "@/features/expenses";
import {
  addCommentAction,
  CommentForm,
  CommentThread,
  TicketForm,
  type TicketFormMode,
  updateTicketAction,
} from "@/features/maintenance";
import { getTicket, listMembers, listTickets } from "@/features/maintenance/server";
import { listProperties } from "@/features/properties";
import { type Crumb, PageHeader } from "@/features/shell";
import { UploadsPanel } from "@/features/uploads";
import { bindFirst } from "@/lib/bind";
import { formatInstant, todayIn } from "@/lib/dates";
import { formatMoney } from "@/lib/money";
import { getOrg, getOrgContext } from "@/lib/org";
import { canManage, canUploadFiles, canWorkAssignedTickets } from "@/lib/roles";
import {
  buttonClass,
  Card,
  EmptyState,
  MonoLabel,
  SectionHeading,
  StatusPill,
} from "@superhost/ui";
import { uuid } from "@superhost/validation";

export async function generateMetadata({
  params,
}: {
  params: Promise<{ id: string }>;
}): Promise<Metadata> {
  const { id } = await params;
  if (!uuid.safeParse(id).success) return { title: "Ticket" };
  const detail = await getTicket(id);
  return { title: detail ? detail.ticket.title : "Ticket" };
}

function expensePrefillFor(propertyId: string, ticketId: string) {
  return { propertyId, ticketId };
}

function ticketCrumbs(propertyName: string): Crumb[] {
  return [{ label: "Maintenance", href: "/maintenance" }, { label: propertyName }];
}

export default async function TicketPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  if (!uuid.safeParse(id).success) notFound();

  const [context, detail, org] = await Promise.all([getOrgContext(), getTicket(id), getOrg()]);
  const crumbs = ticketCrumbs(detail?.ticket.property.name ?? "Ticket");

  if (!detail) {
    return (
      <>
        <PageHeader crumbs={crumbs} title="Not found" />
        <EmptyState label="Not found" action={null}>
          This ticket does not exist, or it is not visible to you.
        </EmptyState>
      </>
    );
  }

  const { ticket, comments } = detail;
  const manager = canManage(context.role);
  const mine =
    canWorkAssignedTickets(context.role) && ticket.assignee?.userId === context.me.user.id;
  const editMode: TicketFormMode | null = manager ? "full" : mine ? "operational" : null;
  const members = manager ? await listMembers() : undefined;
  const today = todayIn(org.timezone);
  // "Record as expense" opens the expense form with this ticket and its property filled in (design-tokens.md §10.4).
  const recordable = canWriteExpenses(context.role);
  const [properties, openTickets] = recordable
    ? await Promise.all([
        listProperties(false),
        listTickets({ open: true, propertyId: ticket.property.id }),
      ])
    : [null, null];
  const recordExpense =
    recordable && properties && openTickets ? (
      <div className="mb-6 flex justify-end">
        <ExpenseDialog
          mode="create"
          action={createExpenseAction}
          prefill={expensePrefillFor(ticket.property.id, ticket.id)}
          properties={properties.data}
          tickets={openTickets.data}
          defaultCurrency={org.defaultCurrency}
          today={today}
          trigger="Record as expense"
          triggerClassName={buttonClass({ variant: "ghost", size: "sm" })}
        />
      </div>
    ) : null;
  const cost =
    ticket.costMinor !== null && ticket.costCurrency
      ? formatMoney(ticket.costMinor, ticket.costCurrency)
      : "Not set";

  return (
    <>
      <PageHeader crumbs={crumbs} title={ticket.title} />
      {recordExpense}

      <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_360px]">
        <div className="flex min-w-0 flex-col gap-6">
          <Card size="sm" className="flex flex-col gap-5">
            <div className="flex flex-wrap items-center gap-3">
              <StatusPill domain="ticket.priority" status={ticket.priority} />
              <StatusPill domain="ticket.status" status={ticket.status} />
              <MonoLabel>Opened {formatInstant(ticket.createdAt, org.timezone)}</MonoLabel>
            </div>

            <dl className="m-0 grid gap-x-6 gap-y-5 sm:grid-cols-2">
              <Field label="Property">
                <Link
                  href={`/properties/${ticket.property.id}`}
                  className="inline-flex min-h-11 items-center underline underline-offset-4"
                >
                  {ticket.property.name}
                </Link>
              </Field>
              <Field label="Assignee">{ticket.assignee?.name ?? "Unassigned"}</Field>
              <Field label="Reported by">{ticket.reportedBy?.name ?? "Unknown"}</Field>
              <Field label="Vendor">{ticket.vendorName || "Not set"}</Field>
              <Field label="Cost">{cost}</Field>
              <Field label="Resolved">
                {ticket.resolvedAt ? formatInstant(ticket.resolvedAt, org.timezone) : "Not yet"}
              </Field>
              {ticket.cleaningTaskId ? (
                <Field label="Raised from">
                  {manager ? (
                    <Link
                      href={`/cleaning/${ticket.cleaningTaskId}`}
                      className="inline-flex min-h-11 items-center underline underline-offset-4"
                    >
                      A cleaning
                    </Link>
                  ) : (
                    "A cleaning"
                  )}
                </Field>
              ) : null}
            </dl>

            {ticket.description ? (
              <p className="m-0 whitespace-pre-line font-sans text-body text-ink">
                {ticket.description}
              </p>
            ) : (
              <p className="m-0 font-sans text-body-sm text-slate">No details added.</p>
            )}
          </Card>

          <Card size="sm" className="flex flex-col gap-5">
            <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
              {editMode === "full" ? "Edit ticket" : "Update"}
            </SectionHeading>
            {editMode ? (
              <TicketForm
                key={`${ticket.id}-${ticket.updatedAt}`}
                mode={editMode}
                action={bindFirst(updateTicketAction, ticket.id)}
                currency={org.defaultCurrency}
                ticket={ticket}
                members={members}
              />
            ) : (
              <p className="m-0 font-sans text-body-sm text-slate">
                Only an owner, admin, manager or the assignee can change this ticket.
              </p>
            )}
          </Card>

          <Card size="sm" className="flex flex-col gap-5">
            <div className="flex items-center justify-between gap-3">
              <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
                Comments
              </SectionHeading>
              <MonoLabel>{comments.length} total</MonoLabel>
            </div>
            <CommentThread comments={comments} timeZone={org.timezone} />
            <div className="border-t border-mortar pt-5">
              <CommentForm action={bindFirst(addCommentAction, ticket.id)} />
            </div>
          </Card>
        </div>

        <div className="flex min-w-0 flex-col gap-6">
          <UploadsPanel
            orgId={context.orgId}
            entityType="maintenance_ticket"
            entityId={ticket.id}
            currentUserId={context.me.user.id}
            canManage={manager}
            canUpload={canUploadFiles(context.role)}
            title="Photos"
          />
        </div>
      </div>
    </>
  );
}

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <dt>
        <MonoLabel>{label}</MonoLabel>
      </dt>
      <dd className="m-0 font-sans text-body text-ink">{children}</dd>
    </div>
  );
}
