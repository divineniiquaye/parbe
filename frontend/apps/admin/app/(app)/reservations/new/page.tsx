import type { Metadata } from "next";

import { listListings } from "@/features/listings";
import { createReservationAction, ReservationForm } from "@/features/reservations";
import { type Crumb, ForbiddenState, PageHeader } from "@/features/shell";
import { isIsoDate } from "@/lib/dates";
import { getOrgContext } from "@/lib/org";
import { canManage } from "@/lib/roles";

export const metadata: Metadata = { title: "New reservation" };

// Constant breadcrumb; react-perf (jsx-no-new-array-as-prop) flags literals made in the render.
const NEW_CRUMBS: Crumb[] = [{ label: "Reservations", href: "/reservations" }, { label: "New" }];

type Listing = Awaited<ReturnType<typeof listListings>>[number];
type RawSearch = { listingId?: string; checkIn?: string; checkOut?: string };

function toListingOptions(listings: Listing[]) {
  return listings.map((listing) => ({
    id: listing.id,
    title: `${listing.title} (${listing.propertyName})`,
    currency: listing.currency,
  }));
}

function prefillFrom(raw: RawSearch) {
  return {
    listingId: raw.listingId,
    checkIn: isIsoDate(raw.checkIn) ? raw.checkIn : undefined,
    checkOut: isIsoDate(raw.checkOut) ? raw.checkOut : undefined,
  };
}

export default async function NewReservationPage({
  searchParams,
}: {
  searchParams: Promise<{ listingId?: string; checkIn?: string; checkOut?: string }>;
}) {
  const [context, raw] = await Promise.all([getOrgContext(), searchParams]);
  if (!canManage(context.role)) {
    return (
      <>
        <PageHeader crumbs={NEW_CRUMBS} title="New reservation" />
        <ForbiddenState what="reservations" />
      </>
    );
  }

  const listings = await listListings();
  const options = toListingOptions(listings);
  if (options.length === 0) {
    return (
      <>
        <PageHeader crumbs={NEW_CRUMBS} title="New reservation" />
        <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
          Add a listing before booking a stay. Stays belong to a listing, which belongs to a
          property.
        </p>
      </>
    );
  }

  return (
    <>
      <PageHeader crumbs={NEW_CRUMBS} title="New reservation" />
      <div className="max-w-form">
        <ReservationForm
          mode="create"
          listings={options}
          prefill={prefillFrom(raw)}
          action={createReservationAction}
        />
      </div>
    </>
  );
}
