import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";

import {
  ArchiveButton,
  ChecklistPanel,
  getChecklist,
  getProperty,
  ListingsPanel,
  listListingsFor,
  listTicketsFor,
  OverviewPanel,
  PropertyTabs,
  TicketsPanel,
  VaultCard,
} from "@/features/properties";
import { type Crumb, PageHeader } from "@/features/shell";
import { UploadsPanel } from "@/features/uploads";
import { webBaseUrl } from "@/features/website";
import { WebsitePanel } from "@/features/website/server";
import { getOrgContext } from "@/lib/org";
import { canManage } from "@/lib/roles";
import { ButtonLink, EmptyState, MonoLabel } from "@superhost/ui";
import { uuid } from "@superhost/validation";

export async function generateMetadata({
  params,
}: {
  params: Promise<{ id: string }>;
}): Promise<Metadata> {
  const { id } = await params;
  if (!uuid.safeParse(id).success) return { title: "Property" };
  const property = await getProperty(id);
  return { title: property?.name ?? "Property" };
}

type PropertyRecord = NonNullable<Awaited<ReturnType<typeof getProperty>>>;
type PropertyTab = Parameters<typeof PropertyTabs>[0]["tabs"][number];

// Constant element and breadcrumb: react-perf flags JSX and array literals made in the render.
const BACK_TO_PROPERTIES = (
  <ButtonLink as={Link} href="/properties" size="sm">
    Back to properties
  </ButtonLink>
);
const PROPERTIES_CRUMBS: Crumb[] = [{ label: "Properties", href: "/properties" }];

function propertyCrumbs(name: string): Crumb[] {
  return [{ label: "Properties", href: "/properties" }, { label: name }];
}

function propertyTabs({
  id,
  property,
  manager,
  archived,
  context,
  checklist,
  listings,
  tickets,
  webBase,
}: {
  id: string;
  property: PropertyRecord;
  manager: boolean;
  archived: boolean;
  context: Awaited<ReturnType<typeof getOrgContext>>;
  checklist: Awaited<ReturnType<typeof getChecklist>>;
  listings: Awaited<ReturnType<typeof listListingsFor>>;
  tickets: Awaited<ReturnType<typeof listTicketsFor>>;
  webBase: string | null;
}): PropertyTab[] {
  return [
    { value: "overview", label: "Overview", content: <OverviewPanel property={property} /> },
    ...(property.access.visible
      ? [
          {
            value: "vault",
            label: "Vault",
            content: (
              <VaultCard
                wifiName={property.wifiName}
                wifiPassword={property.access.wifiPassword}
                doorCode={property.access.doorCode}
                editHref={manager && !archived ? `/properties/${id}/edit` : undefined}
              />
            ),
          },
        ]
      : []),
    ...(manager
      ? [
          {
            value: "listings",
            label: "Listings",
            content: <ListingsPanel listings={listings} canAdd />,
          },
        ]
      : []),
    {
      value: "checklist",
      label: "Checklist",
      content: <ChecklistPanel propertyId={id} items={checklist} canEdit={manager && !archived} />,
    },
    {
      value: "website",
      label: "Website",
      content: (
        <WebsitePanel propertyId={id} canManage={manager} webBase={webBase} kind={property.kind} />
      ),
    },
    {
      value: "files",
      label: "Files",
      content: (
        <UploadsPanel
          orgId={context.orgId}
          entityType="property"
          entityId={id}
          currentUserId={context.me.user.id}
          canManage={manager}
          canUpload={manager && !archived}
          imageLimit={10}
        />
      ),
    },
    {
      value: "tickets",
      label: "Tickets",
      content: <TicketsPanel tickets={tickets} propertyId={id} />,
    },
  ];
}

export default async function PropertyPage({
  params,
  searchParams,
}: {
  params: Promise<{ id: string }>;
  searchParams: Promise<{ photosFailed?: string }>;
}) {
  const { id } = await params;
  const { photosFailed } = await searchParams;
  if (!uuid.safeParse(id).success) notFound();

  const [context, property] = await Promise.all([getOrgContext(), getProperty(id)]);
  if (!property) {
    return (
      <>
        <PageHeader crumbs={PROPERTIES_CRUMBS} title="Not found" />
        <EmptyState label="Not found" action={BACK_TO_PROPERTIES}>
          That property does not exist, or you cannot see it.
        </EmptyState>
      </>
    );
  }

  const manager = canManage(context.role);
  const archived = Boolean(property.archivedAt);
  const [checklist, listings, tickets] = await Promise.all([
    getChecklist(id),
    manager ? listListingsFor(id) : Promise.resolve([]),
    listTicketsFor(id),
  ]);

  const tabs = propertyTabs({
    id,
    property,
    manager,
    archived,
    context,
    checklist,
    listings,
    tickets,
    webBase: webBaseUrl(),
  });

  return (
    <>
      <PageHeader
        crumbs={propertyCrumbs(property.name)}
        title={property.name}
        actions={
          manager ? (
            <>
              {archived ? <MonoLabel>Archived</MonoLabel> : null}
              {archived ? null : (
                <ButtonLink as={Link} href={`/properties/${id}/edit`} variant="ghost" size="sm">
                  Edit
                </ButtonLink>
              )}
              {archived ? null : <ArchiveButton propertyId={id} name={property.name} />}
            </>
          ) : null
        }
      />
      {photosFailed ? (
        <p
          role="status"
          className="mb-6 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate"
        >
          The property was created, but {photosFailed} {photosFailed === "1" ? "photo" : "photos"}{" "}
          could not upload. Add them in Files.
        </p>
      ) : null}
      <PropertyTabs tabs={tabs} />
    </>
  );
}
