import type { Metadata } from "next";
import Link from "next/link";

import { createListingAction, ListingDialog, listListings } from "@/features/listings";
import { listProperties } from "@/features/properties";
import { ForbiddenState, PageHeader } from "@/features/shell";
import { formatMoney } from "@/lib/money";
import { getOrg, getOrgContext } from "@/lib/org";
import { canManage } from "@/lib/roles";
import { EmptyState, MonoLabel, StatusPill, Table, TCell, THead, TRow } from "@superhost/ui";

export const metadata: Metadata = { title: "Listings" };

// Constant element: react-perf (jsx-no-jsx-as-prop) flags JSX built inside the render.
const ADD_A_PROPERTY_FIRST = (
  <Link
    href="/properties/new"
    className="font-sans text-body-sm font-medium text-ink underline underline-offset-4"
  >
    Add a property first
  </Link>
);

function toPropertyOptions(
  properties: { id: string; name: string; kind: "apartment" | "space" }[],
) {
  return properties.map((property) => ({
    id: property.id,
    name: property.name,
    kind: property.kind,
  }));
}

function createListingButton(
  properties: { id: string; name: string; kind: "apartment" | "space" }[],
  defaultCurrency: Parameters<typeof ListingDialog>[0]["defaultCurrency"],
) {
  return (
    <ListingDialog
      mode="create"
      properties={properties}
      defaultCurrency={defaultCurrency}
      action={createListingAction}
      trigger="Add listing"
    />
  );
}

export default async function ListingsPage() {
  const [context, org] = await Promise.all([getOrgContext(), getOrg()]);
  if (!canManage(context.role)) {
    return (
      <>
        <PageHeader title="Listings" />
        <ForbiddenState what="listings" />
      </>
    );
  }

  const [listings, properties] = await Promise.all([listListings(), listProperties(false)]);
  const options = toPropertyOptions(properties.data);

  return (
    <>
      <PageHeader
        title="Listings"
        actions={options.length > 0 ? createListingButton(options, org.defaultCurrency) : null}
      />

      {listings.length === 0 ? (
        <EmptyState label="No listings" action={options.length > 0 ? null : ADD_A_PROPERTY_FIRST}>
          A listing is one channel&apos;s page for a property. Add one, then paste its iCal link to
          sync the calendar.
        </EmptyState>
      ) : (
        <Table label="Listings">
          <THead>
            <TRow>
              <TCell header className="xl:w-full">
                Listing
              </TCell>
              <TCell header>Property</TCell>
              <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                Price
              </TCell>
              <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                Status
              </TCell>
              <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                Last sync
              </TCell>
            </TRow>
          </THead>
          <tbody>
            {listings.map((listing) => (
              <TRow key={listing.id}>
                <TCell label="Listing" className="xl:w-full">
                  <Link
                    href={`/listings/${listing.id}`}
                    className="block min-h-11 py-2 font-medium text-ink underline-offset-4 hover:underline"
                  >
                    {listing.title}
                  </Link>
                  <MonoLabel>{listing.channel}</MonoLabel>
                </TCell>
                <TCell label="Property">{listing.propertyName}</TCell>
                <TCell label="Price" className="xl:w-[1%] xl:whitespace-nowrap font-mono">
                  {formatMoney(listing.nightlyPriceMinor, listing.currency)}
                </TCell>
                <TCell label="Status" className="xl:w-[1%] xl:whitespace-nowrap">
                  <StatusPill domain="listing.status" status={listing.status} />
                </TCell>
                <TCell label="Last sync" className="xl:w-[1%] xl:whitespace-nowrap">
                  {listing.lastSyncStatus ? (
                    <StatusPill domain="ical.sync" status={listing.lastSyncStatus} />
                  ) : (
                    <MonoLabel>Never</MonoLabel>
                  )}
                </TCell>
              </TRow>
            ))}
          </tbody>
        </Table>
      )}
    </>
  );
}
