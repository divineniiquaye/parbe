import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";

import { ButtonLink, Card, DisplayHeading, MonoLabel, SectionHeading, Tag } from "@superhost/ui";
import { isIsoDate } from "@superhost/ui";
import type {
  Property,
  PublicAvailability,
  PublicProperty,
  PublicReviewPage,
} from "@superhost/validation";

import {
  availabilityWindow,
  BookingPanel,
  todayDay,
  unavailableNights,
} from "../../../../features/booking";
import { PropertyGallery } from "../../../../features/homes";
import { amenity } from "../../../../features/homes/amenities";
import { JsonLd } from "../../../../features/marketing";
import {
  PropertyBadgePill,
  propertyReviews,
  RatingLine,
  ReviewsSection,
} from "../../../../features/reviews";
import { ApiError, publicApi } from "../../../../lib/api";
import { factsLine, locationLabel, locationText, money, unitLabel } from "../../../../lib/format";

export const revalidate = 60;

async function loadProperty(slug: string): Promise<PublicProperty> {
  try {
    return await publicApi<PublicProperty>(`/v1/public/properties/${encodeURIComponent(slug)}`, {
      revalidate: 60,
    });
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) notFound();
    throw error;
  }
}

function stayWindow() {
  const today = todayDay();
  const { query, min, max } = availabilityWindow(today);
  return { today, query, min, max };
}

export async function generateMetadata({
  params,
}: {
  params: Promise<{ slug: string }>;
}): Promise<Metadata> {
  const { slug } = await params;
  try {
    const property = await loadProperty(slug);
    const cover = property.photos[0];
    const description =
      property.summary.trim() || property.description.trim().slice(0, 200) || undefined;
    return {
      title: `${property.title} — Ebaar Homes`,
      description,
      keywords:
        property.kind === "space"
          ? [
              property.title,
              `${property.location.neighbourhood} event space`,
              "event space Accra",
              "pool booking Accra",
              "venue hire Accra",
            ]
          : [
              property.title,
              `${property.location.neighbourhood} apartment`,
              "serviced apartment Accra",
              "short stay Accra",
            ],
      alternates: { canonical: `/homes/${property.slug}` },
      openGraph: {
        type: "website",
        title: `${property.title} — Ebaar Homes`,
        description,
        url: `/homes/${property.slug}`,
        images: cover ? [{ url: cover.url, alt: cover.caption || property.title }] : undefined,
      },
      twitter: {
        card: cover ? "summary_large_image" : "summary",
        title: `${property.title} — Ebaar Homes`,
        description,
        images: cover ? [cover.url] : undefined,
      },
    };
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) notFound();
    throw error;
  }
}

function spaceSchemaType(
  kind: Property["spaceType"],
): "EventVenue" | "SportsActivityLocation" | "Place" {
  switch (kind) {
    case "pool":
      return "SportsActivityLocation";
    case "event_space":
    case "meeting_room":
    case "studio":
    case "kitchen":
      return "EventVenue";
    default:
      return "Place";
  }
}

function Fact({ children }: { children: React.ReactNode }) {
  return (
    <li className="inline-flex items-center rounded-tag border border-mortar px-3 py-1 font-mono text-caption uppercase text-slate">
      {children}
    </li>
  );
}

function first(value: string | string[] | undefined): string | undefined {
  return Array.isArray(value) ? value[0] : value;
}

function initialStayFrom(
  searchParams: Record<string, string | string[] | undefined>,
  maxGuests: number,
  kind: "apartment" | "space",
): { stay: { from: string; to: string } | null; guests?: number } {
  const checkIn = first(searchParams.checkIn);
  const checkOut = first(searchParams.checkOut);
  const today = todayDay();
  const valid =
    checkIn &&
    checkOut &&
    isIsoDate(checkIn) &&
    isIsoDate(checkOut) &&
    checkIn >= today &&
    (checkOut > checkIn || (kind === "space" && checkOut === checkIn));
  const rawGuests = Number(first(searchParams.guests) ?? "");
  const guests =
    Number.isInteger(rawGuests) && rawGuests >= 1 && rawGuests <= maxGuests ? rawGuests : undefined;
  return { stay: valid ? { from: checkIn, to: checkOut } : null, guests };
}

export default async function PropertyPage({
  params,
  searchParams,
}: {
  params: Promise<{ slug: string }>;
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const { slug } = await params;
  const property = await loadProperty(slug);
  const { query, min, max } = stayWindow();
  const initial = initialStayFrom(await searchParams, property.maxGuests, property.kind);

  let availability: { min: string; max: string; unavailable: string[] };
  try {
    const body = await publicApi<PublicAvailability>(
      `/v1/public/properties/${encodeURIComponent(property.slug)}/availability`,
      { query, revalidate: 30 },
    );
    availability = { min, max, unavailable: unavailableNights(body.days) };
  } catch {
    // The quote still refuses taken dates with a sentence; the picker just cannot grey them out.
    availability = { min, max, unavailable: [] };
  }

  // A review-list outage must not take the whole property page down; the rating line still shows.
  let reviews: PublicReviewPage | null = null;
  try {
    reviews = await propertyReviews(property.slug, { limit: 6, revalidate: 60 });
  } catch {
    reviews = null;
  }

  const checkIn = property.checkInTime.slice(0, 5);
  const checkOut = property.checkOutTime.slice(0, 5);
  const paragraphs = property.description
    .split(/\n{2,}/)
    .map((part) => part.trim())
    .filter((part) => part.length > 0);
  const base = (process.env.NEXT_PUBLIC_WEB_URL ?? "https://ebaarhomes.com").replace(/\/+$/, "");
  const isSpace = property.kind === "space";
  const schemaType = isSpace ? spaceSchemaType(property.spaceType) : "Apartment";
  const propertySchema = {
    "@context": "https://schema.org",
    "@type": schemaType,
    name: property.title,
    description: property.summary || property.description.slice(0, 300),
    url: `${base}/homes/${property.slug}`,
    image: property.photos.slice(0, 6).map((photo) => photo.url),
    address: {
      "@type": "PostalAddress",
      addressLocality: property.location.city,
      addressRegion: property.location.region,
      addressCountry: property.location.countryCode,
    },
    ...(isSpace
      ? { maximumAttendeeCapacity: property.maxGuests }
      : {
          numberOfRooms: property.bedrooms,
          numberOfBathroomsTotal: property.bathrooms,
        }),
    occupancy: { "@type": "QuantitativeValue", maxValue: property.maxGuests },
    amenityFeature: property.amenities.map((key) => ({
      "@type": "LocationFeatureSpecification",
      name: amenity(key).label,
      value: true,
    })),
    checkinTime: property.checkInTime,
    checkoutTime: property.checkOutTime,
    offers: {
      "@type": "Offer",
      price: property.nightlyPriceMinor / 100,
      priceCurrency: property.currency,
      availability: "https://schema.org/InStock",
      url: `${base}/homes/${property.slug}`,
    },
  };

  return (
    <div className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 pt-6 pb-28 md:px-6 md:pt-10 lg:pb-16">
      <JsonLd json={JSON.stringify(propertySchema)} />
      <div className="flex flex-col gap-8">
        <PropertyGallery photos={property.photos} title={property.title} />

        <div className="lg:grid lg:grid-cols-[minmax(0,1fr)_380px] lg:items-start lg:gap-10">
          <div className="flex flex-col gap-8">
            <header className="flex flex-col gap-3">
              <MonoLabel>{locationLabel(property.location)}</MonoLabel>
              <DisplayHeading as="h1" size="lg">
                {property.title}
              </DisplayHeading>
              {property.summary.trim() ? (
                <p className="m-0 max-w-[62ch] font-sans text-subheading-lg text-slate">
                  {property.summary}
                </p>
              ) : null}
              <ul className="m-0 flex list-none flex-wrap gap-2 p-0">
                <Fact>{factsLine(property)}</Fact>
                <Fact>
                  {property.minNights}–{property.maxNights} {unitLabel(property.kind)}s
                </Fact>
              </ul>
              {property.rating || property.badge ? (
                <div className="flex flex-wrap items-center gap-3">
                  {property.rating ? <RatingLine rating={property.rating} /> : null}
                  <PropertyBadgePill badge={property.badge} />
                </div>
              ) : null}
            </header>

            {paragraphs.length > 0 ? (
              <section className="flex flex-col gap-4" aria-labelledby="about-heading">
                <SectionHeading as="h2" id="about-heading">
                  The {isSpace ? "space" : "apartment"}
                </SectionHeading>
                {paragraphs.map((paragraph) => (
                  <p
                    key={paragraph.slice(0, 60)}
                    className="m-0 max-w-[68ch] font-sans text-body leading-[1.5] text-slate"
                  >
                    {paragraph}
                  </p>
                ))}
              </section>
            ) : null}

            {property.amenities.length > 0 ? (
              <section className="flex flex-col gap-4" aria-labelledby="amenities-heading">
                <SectionHeading as="h2" id="amenities-heading">
                  What is here
                </SectionHeading>
                <ul className="m-0 grid list-none grid-cols-1 gap-3 p-0 sm:grid-cols-2">
                  {property.amenities.map((key) => {
                    const item = amenity(key);
                    const Icon = item.icon;
                    return (
                      <li key={key} className="flex items-center gap-3">
                        <Icon
                          aria-hidden="true"
                          size={20}
                          strokeWidth={1.5}
                          className="shrink-0 text-taupe"
                        />
                        <span className="font-sans text-body text-ink">{item.label}</span>
                      </li>
                    );
                  })}
                </ul>
              </section>
            ) : null}

            <section className="grid gap-4 sm:grid-cols-2" aria-labelledby="stay-info-heading">
              <h2 id="stay-info-heading" className="sr-only">
                Check-in, check-out and house rules
              </h2>
              <Card tone="mist" size="sm" className="flex flex-col gap-3">
                <h3 className="m-0 font-sans text-subheading font-medium text-ink">
                  {isSpace ? "Access times" : "Check-in and check-out"}
                </h3>
                <p className="m-0 font-sans text-body-sm text-slate">
                  {isSpace ? "Access from" : "Check in from"}{" "}
                  <span className="font-mono text-ink">{checkIn}</span>,{" "}
                  {isSpace ? "until" : "check out by"}{" "}
                  <span className="font-mono text-ink">{checkOut}</span>.
                </p>
                <p className="m-0 font-sans text-body-sm text-slate">
                  {isSpace
                    ? "Tell us how you plan to use the space and we will have it ready."
                    : "We meet you at the door and show you around."}
                </p>
              </Card>
              <Card tone="mist" size="sm" className="flex flex-col gap-3">
                <h3 className="m-0 font-sans text-subheading font-medium text-ink">House rules</h3>
                <p className="m-0 whitespace-pre-line font-sans text-body-sm leading-[1.5] text-slate">
                  {property.houseRules.trim() ||
                    "Ask us about anything not listed here before you book."}
                </p>
              </Card>
            </section>

            {reviews ? (
              <ReviewsSection
                propertySlug={property.slug}
                rating={property.rating}
                initialReviews={reviews.data}
                initialCursor={reviews.nextCursor}
              />
            ) : null}

            <section className="flex flex-col gap-3" aria-labelledby="location-heading">
              <SectionHeading as="h2" id="location-heading">
                Where you will be
              </SectionHeading>
              <p className="m-0 font-sans text-body text-slate">
                {locationText(property.location)}
              </p>
              <p className="m-0 font-sans text-body-sm text-slate">
                We send the exact address once your stay is confirmed.
              </p>
            </section>

            <Card
              tone="sand"
              size="sm"
              className="flex flex-wrap items-center justify-between gap-4"
            >
              <div className="flex flex-col gap-1">
                <Tag>Book direct</Tag>
                <p className="m-0 font-sans text-body text-ink">
                  {money(property.nightlyPriceMinor, property.currency)} per{" "}
                  {unitLabel(property.kind)}, no platform fee.
                </p>
              </div>
              <ButtonLink as={Link} href={isSpace ? "/spaces" : "/homes"} variant="ghost" size="sm">
                {isSpace ? "See all spaces" : "See our other apartments"}
              </ButtonLink>
            </Card>
          </div>

          <BookingPanel
            property={property}
            availability={availability}
            initialStay={initial.stay}
            initialGuests={initial.guests}
          />
        </div>
      </div>
    </div>
  );
}
