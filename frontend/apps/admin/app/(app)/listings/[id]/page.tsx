import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";

import {
  DeleteListing,
  ExportLink,
  getListing,
  hasChannelLinks,
  IcalPanel,
  ListingDialog,
  updateListingAction,
} from "@/features/listings";
import { type Crumb, ForbiddenState, PageHeader } from "@/features/shell";
import { bindFirst } from "@/lib/bind";
import { serverEnv } from "@/lib/env";
import { formatMoney } from "@/lib/money";
import { getOrg, getOrgContext } from "@/lib/org";
import { canManage } from "@/lib/roles";
import { Card, EmptyState, MonoLabel, SectionHeading, StatusPill, Tag } from "@superhost/ui";
import { uuid } from "@superhost/validation";

export async function generateMetadata({
  params,
}: {
  params: Promise<{ id: string }>;
}): Promise<Metadata> {
  const { id } = await params;
  if (!uuid.safeParse(id).success) return { title: "Listing" };
  const listing = await getListing(id);
  return { title: listing?.title ?? "Listing" };
}

// Breadcrumbs are built outside the JSX: react-perf flags array literals made in the render.
const LISTINGS_CRUMBS: Crumb[] = [{ label: "Listings", href: "/listings" }];

function listingCrumbs(title: string): Crumb[] {
  return [{ label: "Listings", href: "/listings" }, { label: title }];
}

export default async function ListingPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  if (!uuid.safeParse(id).success) notFound();

  const [context, org, listing] = await Promise.all([getOrgContext(), getOrg(), getListing(id)]);
  if (!canManage(context.role)) {
    return (
      <>
        <PageHeader crumbs={LISTINGS_CRUMBS} title="Listing" />
        <ForbiddenState what="listings" />
      </>
    );
  }
  if (!listing) {
    return (
      <>
        <PageHeader crumbs={LISTINGS_CRUMBS} title="Not found" />
        <EmptyState label="Not found" action={null}>
          That listing does not exist, or you cannot see it.{" "}
          <Link
            href="/listings"
            className="inline-flex min-h-11 items-center underline underline-offset-4"
          >
            Back to listings
          </Link>
        </EmptyState>
      </>
    );
  }

  const linked = hasChannelLinks(listing.channel);
  const exportUrl = listing.icalExportPath
    ? `${serverEnv().SUPERHOST_API_URL}${listing.icalExportPath}`
    : null;

  return (
    <>
      <PageHeader
        crumbs={listingCrumbs(listing.title)}
        title={listing.title}
        actions={
          <>
            <ListingDialog
              mode="edit"
              listing={listing}
              defaultCurrency={org.defaultCurrency}
              action={bindFirst(updateListingAction, id)}
              trigger="Edit"
              triggerClassName="inline-flex min-h-11 cursor-pointer items-center justify-center rounded-btn-sm border-[1.5px] border-slate px-4 py-2.5 font-sans text-body-sm font-medium text-slate hover:border-ink hover:text-ink"
            />
            <DeleteListing listingId={id} title={listing.title} />
          </>
        }
      />

      <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_360px]">
        <Card size="sm" className="flex h-fit min-w-0 flex-col gap-5 xl:col-start-2 xl:row-start-1">
          <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
            Details
          </SectionHeading>
          <dl className="m-0 grid gap-x-6 gap-y-5 sm:grid-cols-2">
            <Field label="Channel">
              <Tag>{listing.channel}</Tag>
            </Field>
            <Field label="Status">
              <StatusPill domain="listing.status" status={listing.status} />
            </Field>
            <Field label="Nightly price">
              {formatMoney(listing.nightlyPriceMinor, listing.currency)}
            </Field>
            <Field label="Property">
              <Link
                href={`/properties/${listing.propertyId}`}
                className="inline-flex min-h-11 items-center underline underline-offset-4"
              >
                {listing.propertyName}
              </Link>
            </Field>
            {linked ? (
              <Field label="Listing page">
                {listing.externalUrl ? (
                  <a
                    href={listing.externalUrl}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="inline-flex min-h-11 items-center break-all underline underline-offset-4"
                  >
                    Open on {listing.channel}
                  </a>
                ) : (
                  "Not set"
                )}
              </Field>
            ) : null}
          </dl>
        </Card>

        {linked ? (
          <div className="min-w-0 xl:col-start-1 xl:row-start-1">
            <IcalPanel
              listing={listing}
              timezone={org.timezone}
              canEdit
              saveAction={bindFirst(updateListingAction, id)}
            />
          </div>
        ) : null}

        <div className={linked ? "min-w-0 xl:col-span-2" : "min-w-0 xl:col-start-1 xl:row-start-1"}>
          <ExportLink url={exportUrl} listingId={id} />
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
