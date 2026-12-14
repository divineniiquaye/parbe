import Image from "next/image";
import Link from "next/link";

import { Card, MonoLabel, Tag } from "@superhost/ui";
import { type Property, spaceTypeLabel } from "@superhost/validation";

export function PropertyCard({ property }: { property: Property }) {
  const place = [property.address.city, property.address.region].filter(Boolean).join(", ");
  return (
    <Link
      href={`/properties/${property.id}`}
      className="group block h-full w-full rounded-card-sm focus-visible:outline-offset-4"
    >
      <Card
        size="sm"
        className="flex h-full flex-col gap-4 transition-transform duration-fast ease-out-quart group-hover:-translate-y-0.5 motion-reduce:transition-none motion-reduce:group-hover:translate-y-0"
      >
        <div className="relative aspect-[4/3] overflow-hidden rounded-btn-sm bg-mist">
          {property.coverPhotoUrl ? (
            <Image
              src={property.coverPhotoUrl}
              alt={`Photo of ${property.name}`}
              fill
              sizes="(min-width: 1280px) 30vw, (min-width: 768px) 45vw, 100vw"
              className="object-cover transition-transform duration-base ease-out-quart group-hover:scale-[1.02] motion-reduce:transition-none motion-reduce:group-hover:scale-100"
            />
          ) : (
            <span className="absolute inset-x-0 bottom-0 p-3">
              <MonoLabel>No photo yet</MonoLabel>
            </span>
          )}
        </div>

        <div className="flex min-w-0 flex-1 flex-col gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="m-0 break-words font-sans text-subheading-lg font-book uppercase text-ink">
              {property.name}
            </h2>
            {property.kind === "space" ? <Tag>{spaceTypeLabel(property.spaceType)}</Tag> : null}
          </div>
          <p className="m-0 font-sans text-body-sm text-slate">{place || "No address yet"}</p>
        </div>

        <div className="flex flex-wrap items-center gap-x-4 gap-y-2 border-t border-mortar pt-3">
          <MonoLabel>
            {property.kind === "space"
              ? `${spaceTypeLabel(property.spaceType)} · up to ${property.maxGuests} guests`
              : `${property.bedrooms} bd · ${property.bathrooms} ba · ${property.maxGuests} guests`}
          </MonoLabel>
          <MonoLabel>
            {property.listingCount} {property.listingCount === 1 ? "listing" : "listings"}
          </MonoLabel>
          {property.archivedAt ? (
            <span className="rounded-tag border border-mortar bg-mist px-3 py-1 font-mono text-caption uppercase text-slate">
              Archived
            </span>
          ) : null}
        </div>
      </Card>
    </Link>
  );
}
