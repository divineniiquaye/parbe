import type { Metadata } from "next";
import Link from "next/link";

import { createTicketAction, TicketForm } from "@/features/maintenance";
import { listMembers } from "@/features/maintenance/server";
import { listProperties } from "@/features/properties";
import { type Crumb, PageHeader } from "@/features/shell";
import { getOrg, getOrgContext } from "@/lib/org";
import { canManage } from "@/lib/roles";
import { ButtonLink, EmptyState } from "@superhost/ui";
import { uuid } from "@superhost/validation";

export const metadata: Metadata = { title: "New ticket" };

// Constants: a breadcrumb and an element. react-perf flags literals and JSX built in the render.
const NEW_TICKET_CRUMBS: Crumb[] = [
  { label: "Maintenance", href: "/maintenance" },
  { label: "New" },
];
const ADD_A_PROPERTY = (
  <ButtonLink as={Link} href="/properties/new" size="sm">
    Add a property
  </ButtonLink>
);

function toPropertyOptions(properties: { id: string; name: string }[]) {
  return properties.map((property) => ({ id: property.id, name: property.name }));
}

export default async function NewTicketPage({
  searchParams,
}: {
  searchParams: Promise<{ propertyId?: string }>;
}) {
  const [context, org, properties, raw] = await Promise.all([
    getOrgContext(),
    getOrg(),
    listProperties(false),
    searchParams,
  ]);

  if (properties.data.length === 0) {
    return (
      <>
        <PageHeader crumbs={NEW_TICKET_CRUMBS} title="New ticket" />
        <EmptyState label="No properties" action={ADD_A_PROPERTY}>
          A ticket belongs to a property. Add one first.
        </EmptyState>
      </>
    );
  }

  const members = canManage(context.role) ? await listMembers() : undefined;
  const prefill =
    uuid.safeParse(raw.propertyId).success &&
    properties.data.some((property) => property.id === raw.propertyId)
      ? raw.propertyId
      : undefined;

  return (
    <>
      <PageHeader crumbs={NEW_TICKET_CRUMBS} title="New ticket" />
      <div className="min-w-0">
        <TicketForm
          mode="create"
          action={createTicketAction}
          currency={org.defaultCurrency}
          properties={toPropertyOptions(properties.data)}
          members={members}
          prefillPropertyId={prefill}
        />
      </div>
    </>
  );
}
