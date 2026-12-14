import type { Metadata } from "next";
import Link from "next/link";

import { AUDIT_ENTITY_LABELS, AUDIT_ENTITY_TYPES, AuditTable } from "@/features/audit";
import { listAudit } from "@/features/audit/server";
import { FilterForm, ForbiddenState, PageHeader } from "@/features/shell";
import { getOrg, getOrgContext } from "@/lib/org";
import { canManage } from "@/lib/roles";
import {
  ButtonLink,
  EmptyState,
  Field,
  FieldLabel,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@superhost/ui";

export const metadata: Metadata = { title: "Audit" };

export default async function AuditPage({
  searchParams,
}: {
  searchParams: Promise<{ entityType?: string; cursor?: string }>;
}) {
  const context = await getOrgContext();
  if (!canManage(context.role)) {
    return (
      <>
        <PageHeader title="Audit" />
        <ForbiddenState what="the audit log" />
      </>
    );
  }

  const raw = await searchParams;
  const filters = {
    entityType: AUDIT_ENTITY_TYPES.includes(raw.entityType ?? "") ? raw.entityType : undefined,
    cursor: raw.cursor || undefined,
  };
  const [page, org] = await Promise.all([listAudit(filters), getOrg()]);

  const nextHref = page.nextCursor
    ? `/audit?${new URLSearchParams({
        ...(filters.entityType ? { entityType: filters.entityType } : {}),
        cursor: page.nextCursor,
      }).toString()}`
    : null;

  return (
    <>
      <PageHeader title="Audit" />

      <FilterForm
        query={filters.entityType ?? ""}
        className="mb-6 grid gap-3 rounded-card-sm bg-paper p-4 sm:grid-cols-[18rem_auto] sm:items-end"
      >
        <Field>
          <FieldLabel>Entity</FieldLabel>
          <Select name="entityType" items={entityChoices()} defaultValue={filters.entityType ?? ""}>
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="">Every entity</SelectItem>
              {AUDIT_ENTITY_TYPES.map((type) => (
                <SelectItem key={type} value={type}>
                  {AUDIT_ENTITY_LABELS[type]}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <div className="flex gap-3">
          <button
            type="submit"
            className="inline-flex min-h-11 cursor-pointer items-center rounded-btn bg-terracotta px-6 py-4 font-sans text-body font-medium text-ink hover:bg-clay hover:text-paper"
          >
            Apply
          </button>
          <Link
            href="/audit"
            data-filter-clear
            className="inline-flex min-h-11 items-center px-2 font-sans text-body-sm font-medium text-ink underline underline-offset-4"
          >
            Clear
          </Link>
        </div>
      </FilterForm>

      {page.data.length === 0 ? (
        <EmptyState label="No changes yet" action={null}>
          Changes appear here as the team works: stays, cleanings, tickets, settings and
          invitations.
        </EmptyState>
      ) : (
        <>
          <AuditTable entries={page.data} timeZone={org.timezone} />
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

function entityChoices() {
  return [
    { value: "", label: "Every entity" },
    ...AUDIT_ENTITY_TYPES.map((type) => ({ value: type, label: AUDIT_ENTITY_LABELS[type] })),
  ];
}
