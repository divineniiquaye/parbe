import Link from "next/link";

import { buttonClass, Card, MonoLabel } from "@superhost/ui";
import type { PublicPropertySummary } from "@superhost/validation";

import { factsLine, locationLabel, money, unitLabel } from "../../../lib/format";
import { PropertyBadgePill, RatingLine } from "../../reviews";
import { PropertyPhoto } from "./property-photo";

export function PropertyCard({
  property,
  titleAs: Title = "h2",
  search,
}: {
  property: PublicPropertySummary;
  titleAs?: "h2" | "h3";
  search?: { checkIn?: string; checkOut?: string; guests?: number };
}) {
  const query = new URLSearchParams();
  if (search?.checkIn && search.checkOut) {
    query.set("checkIn", search.checkIn);
    query.set("checkOut", search.checkOut);
  }
  if (search?.guests && search.guests > 1) query.set("guests", String(search.guests));
  const suffix = query.toString();
  return (
    <Link
      href={`/homes/${property.slug}${suffix ? `?${suffix}` : ""}`}
      className="group flex h-full w-full flex-col rounded-card"
    >
      <Card className="flex h-full flex-col gap-4 transition-colors duration-fast ease-out-quart group-hover:bg-mist motion-reduce:transition-none">
        <PropertyPhoto
          photo={property.coverPhoto}
          title={property.title}
          sizes="(min-width: 1024px) 33vw, (min-width: 640px) 50vw, 100vw"
          className="aspect-[4/3] rounded-card-sm"
        />
        <div className="flex flex-1 flex-col gap-2">
          <MonoLabel>{locationLabel(property.location)}</MonoLabel>
          {property.badge ? (
            <div className="flex">
              <PropertyBadgePill badge={property.badge} />
            </div>
          ) : null}
          <Title className="m-0 font-sans text-subheading-lg font-book uppercase leading-[1.2] text-ink">
            {property.title}
          </Title>
          <p className="m-0 font-sans text-body-sm text-slate">{factsLine(property)}</p>
          {property.rating ? <RatingLine rating={property.rating} /> : null}
          <div className="mt-auto flex flex-wrap items-center justify-between gap-3 pt-3">
            <p className="m-0">
              <span className="font-mono text-body text-ink">
                {money(property.nightlyPriceMinor, property.currency)}
              </span>{" "}
              <span className="font-sans text-body-sm text-slate">
                / {unitLabel(property.kind)}
              </span>
            </p>
            <span className={buttonClass({ variant: "ghost", size: "sm" })}>
              View {property.kind === "space" ? "space" : "apartment"}
            </span>
          </div>
        </div>
      </Card>
    </Link>
  );
}
