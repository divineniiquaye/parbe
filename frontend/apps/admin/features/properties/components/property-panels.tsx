import Link from "next/link";

import { bindFirst } from "@/lib/bind";
import { formatMoney } from "@/lib/money";
import { ButtonLink, Card, MonoLabel, SectionHeading, StatusPill, Tag } from "@superhost/ui";
import {
  type ChecklistItem,
  type Listing,
  type Property,
  spaceTypeLabel,
  type Ticket,
} from "@superhost/validation";

import { saveChecklistAction } from "../actions";
import { ChecklistEditor } from "./checklist-editor";

/* Server-rendered tab panels for a property. Each one is a plain function of its data. */

export function OverviewPanel({ property }: { property: Property }) {
  const country = property.address.countryCode
    ? countryName(property.address.countryCode)
    : undefined;
  const address = [
    property.address.line1,
    property.address.line2,
    [property.address.city, property.address.region, property.address.postalCode]
      .filter(Boolean)
      .join(" "),
    country,
  ].filter(Boolean);

  return (
    <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_360px]">
      <Card size="sm" className="flex min-w-0 flex-col gap-6">
        <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
          Details
        </SectionHeading>
        <dl className="m-0 grid gap-x-6 gap-y-5 sm:grid-cols-2">
          <Field label="Address">
            {address.length > 0
              ? address.map((line) => (
                  <span key={line} className="block">
                    {line}
                  </span>
                ))
              : "Not set"}
          </Field>
          <Field label="Time zone">{property.timezone}</Field>
          <Field label="Type">
            {property.kind === "space" ? spaceTypeLabel(property.spaceType) : "Apartment"}
          </Field>
          {property.kind === "space" ? (
            <Field label="Capacity">{property.maxGuests} guests</Field>
          ) : (
            <>
              <Field label="Layout">
                {property.bedrooms} {plural(property.bedrooms, "bedroom")} · {property.bathrooms}{" "}
                {plural(property.bathrooms, "bathroom")}
                {property.halfBathrooms > 0 ? ` · ${property.halfBathrooms} half` : ""}
              </Field>
              <Field label="Max guests">{property.maxGuests}</Field>
            </>
          )}
          <Field label={property.kind === "space" ? "Access from" : "Check-in"}>
            {property.checkInTime}
          </Field>
          <Field label={property.kind === "space" ? "Access until" : "Check-out"}>
            {property.checkOutTime}
          </Field>
          <Field label="Parking">{property.parkingInfo || "Not set"}</Field>
          <Field label="Wifi network">{property.wifiName || "Not set"}</Field>
        </dl>
        {property.houseRules ? (
          <Field label="House rules">
            <span className="whitespace-pre-line">{property.houseRules}</span>
          </Field>
        ) : null}
        {property.notes ? (
          <Field label="Notes for the team">
            <span className="whitespace-pre-line">{property.notes}</span>
          </Field>
        ) : null}
      </Card>

      <Card size="sm" className="flex flex-col gap-4">
        <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
          Amenities
        </SectionHeading>
        {property.amenities.length > 0 ? (
          <ul className="m-0 flex list-none flex-wrap gap-2 p-0">
            {property.amenities.map((amenity) => (
              <li key={amenity}>
                <Tag>{amenity.replaceAll("_", " ")}</Tag>
              </li>
            ))}
          </ul>
        ) : (
          <p className="m-0 font-sans text-body-sm text-slate">No amenities listed.</p>
        )}
      </Card>
    </div>
  );
}

export function ListingsPanel({ listings, canAdd }: { listings: Listing[]; canAdd: boolean }) {
  return (
    <Card size="sm" className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
          Listings
        </SectionHeading>
        {canAdd ? (
          <ButtonLink as={Link} href="/listings" variant="ghost" size="sm">
            Manage listings
          </ButtonLink>
        ) : null}
      </div>
      {listings.length === 0 ? (
        <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
          No listings for this property yet. A listing is one channel's page for it, such as Airbnb.
        </p>
      ) : (
        <ul className="m-0 flex list-none flex-col p-0">
          {listings.map((listing) => (
            <li key={listing.id} className="border-t border-mortar first:border-t-0">
              <Link
                href={`/listings/${listing.id}`}
                className="-mx-2 flex min-h-11 flex-col gap-2 rounded-btn-sm px-2 py-3 hover:bg-mist md:flex-row md:items-center md:justify-between"
              >
                <span className="min-w-0">
                  <span className="block truncate font-sans text-body font-medium text-ink">
                    {listing.title}
                  </span>
                  <span className="block font-mono text-caption uppercase text-slate">
                    {listing.channel} · {formatMoney(listing.nightlyPriceMinor, listing.currency)} a
                    night
                  </span>
                </span>
                <StatusPill domain="listing.status" status={listing.status} />
              </Link>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}

export function ChecklistPanel({
  propertyId,
  items,
  canEdit,
}: {
  propertyId: string;
  items: ChecklistItem[];
  canEdit: boolean;
}) {
  return (
    <Card size="sm" className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
          Turnover checklist
        </SectionHeading>
        <MonoLabel>{items.length} items</MonoLabel>
      </div>
      {canEdit ? (
        <ChecklistEditor items={items} action={bindFirst(saveChecklistAction, propertyId)} />
      ) : items.length === 0 ? (
        <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
          No checklist items yet.
        </p>
      ) : (
        <ol className="m-0 flex list-decimal flex-col gap-2 pl-6 font-sans text-body text-ink">
          {items.map((item) => (
            <li key={item.id}>{item.label}</li>
          ))}
        </ol>
      )}
    </Card>
  );
}

export function TicketsPanel({
  tickets,
  propertyId,
}: {
  tickets: Ticket[] | null;
  propertyId: string;
}) {
  return (
    <Card size="sm" className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
          Tickets
        </SectionHeading>
        <ButtonLink
          as={Link}
          href={`/maintenance/new?propertyId=${propertyId}`}
          variant="ghost"
          size="sm"
        >
          Report an issue
        </ButtonLink>
      </div>
      {tickets === null ? (
        <p
          role="alert"
          className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-danger"
        >
          Tickets could not load. Refresh the page to try again.
        </p>
      ) : tickets.length === 0 ? (
        <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
          No tickets for this property.
        </p>
      ) : (
        <ul className="m-0 flex list-none flex-col p-0">
          {tickets.map((ticket) => (
            <li key={ticket.id} className="border-t border-mortar first:border-t-0">
              <Link
                href={`/maintenance/${ticket.id}`}
                className="-mx-2 flex min-h-11 flex-col gap-2 rounded-btn-sm px-2 py-3 hover:bg-mist md:flex-row md:items-center md:justify-between"
              >
                <span className="min-w-0 truncate font-sans text-body font-medium text-ink">
                  {ticket.title}
                </span>
                <span className="flex flex-wrap gap-2">
                  <StatusPill domain="ticket.priority" status={ticket.priority} />
                  <StatusPill domain="ticket.status" status={ticket.status} />
                </span>
              </Link>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}

function countryName(code: string): string {
  return code === "GH" ? "Ghana" : code;
}

function plural(count: number, word: string): string {
  return count === 1 ? word : `${word}s`;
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
