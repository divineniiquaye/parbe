import type { Metadata } from "next";
import { headers } from "next/headers";
import Link from "next/link";
import { notFound, redirect } from "next/navigation";

import { ButtonLink, Card, DisplayHeading, MonoLabel, SectionHeading } from "@superhost/ui";
import {
  type GuestMe,
  type PublicExperience,
  type PublicProperty,
  publicQuoteQuery,
  type Quote,
} from "@superhost/validation";

import { BookingForm, firstQuoteProblem } from "../../../../../features/booking";
import { experiencesInCurrency } from "../../../../../features/experiences";
import { PropertyPhoto } from "../../../../../features/homes";
import { ApiError, guestApi, publicApi, publicExperiences } from "../../../../../lib/api";
import { auth } from "../../../../../lib/auth";
import {
  dateLabel,
  guestsLabel,
  locationLabel,
  money,
  stayLengthLabel,
  stayRangeLabel,
} from "../../../../../lib/format";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Request to book — Ebaar Homes",
  robots: { index: false, follow: false },
};

function first(value: string | string[] | undefined): string | undefined {
  return Array.isArray(value) ? value[0] : value;
}

function timeOf(value: string | undefined): string | undefined {
  return value !== undefined && /^([01]\d|2[0-3]):[0-5]\d$/.test(value) ? value : undefined;
}

export default async function BookPage({
  params,
  searchParams,
}: {
  params: Promise<{ slug: string }>;
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const { slug } = await params;
  const query = await searchParams;

  const parsed = publicQuoteQuery.safeParse({
    checkIn: first(query.checkIn),
    checkOut: first(query.checkOut),
    guests: first(query.guests) ?? 1,
  });
  if (!parsed.success) redirect(`/homes/${encodeURIComponent(slug)}`);

  const stay = parsed.data;
  const requestedStart = timeOf(first(query.startTime));
  const requestedEnd = timeOf(first(query.endTime));
  const returnQuery = new URLSearchParams({
    checkIn: stay.checkIn,
    checkOut: stay.checkOut,
    guests: String(stay.guests ?? 1),
  });
  if (requestedStart) returnQuery.set("startTime", requestedStart);
  if (requestedEnd) returnQuery.set("endTime", requestedEnd);
  const returnPath = `/homes/${encodeURIComponent(slug)}/book?${returnQuery.toString()}`;

  const session = await auth.api.getSession({ headers: await headers() });
  if (!session) redirect(`/sign-in?next=${encodeURIComponent(returnPath)}`);

  let property: PublicProperty;
  try {
    property = await publicApi<PublicProperty>(`/v1/public/properties/${encodeURIComponent(slug)}`);
  } catch (error) {
    if (error instanceof ApiError && error.status === 404) notFound();
    throw error;
  }

  const startTime = requestedStart ?? property.checkInTime.slice(0, 5);
  const endTime = requestedEnd ?? property.checkOutTime.slice(0, 5);
  const sameDay = property.kind === "space" && stay.checkIn === stay.checkOut;

  let quote: Quote;
  try {
    quote = await publicApi<Quote>(
      `/v1/public/properties/${encodeURIComponent(property.slug)}/quote`,
      { query: { checkIn: stay.checkIn, checkOut: stay.checkOut, guests: stay.guests ?? 1 } },
    );
  } catch (error) {
    if (error instanceof ApiError && error.status === 400) {
      return (
        <div className="mx-auto w-full max-w-[720px] px-4 py-16 md:px-6">
          <Card className="flex flex-col gap-4">
            <MonoLabel>02 / Request to book</MonoLabel>
            <DisplayHeading as="h1" size="md">
              Check those dates
            </DisplayHeading>
            <p className="m-0 font-sans text-body text-slate">
              Those dates or times are not valid for this{" "}
              {property.kind === "space" ? "space" : "apartment"}. Pick them again on its page.
            </p>
            <ButtonLink as={Link} href={`/homes/${property.slug}`} className="w-fit">
              Back to the {property.kind === "space" ? "space" : "apartment"}
            </ButtonLink>
          </Card>
        </div>
      );
    }
    throw error;
  }
  const problem = firstQuoteProblem(quote.problems, {
    minNights: property.minNights,
    maxNights: property.maxNights,
    maxGuests: property.maxGuests,
    kind: property.kind,
  });

  // The picker offers the active experiences in the stay's currency (design-tokens.md §6). A
  // catalogue read that fails hides the section: extras never block a booking request.
  const catalogue = await publicExperiences().catch(() => [] as PublicExperience[]);
  const experiences = experiencesInCurrency(catalogue, quote.currency);

  const me = await guestApi<GuestMe>("/v1/guest/me");
  const guestName = me.name.trim() || session.user.name || "";
  const phone = me.phoneVerified && me.phone ? me.phone : "";

  return (
    <div className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 py-10 md:px-6 md:py-16">
      <div className="mx-auto flex w-full max-w-[720px] flex-col gap-6">
        <header className="flex flex-col gap-3">
          <MonoLabel>02 / Request to book</MonoLabel>
          <DisplayHeading as="h1" size="md">
            Send a request
          </DisplayHeading>
          <p className="m-0 font-sans text-body-sm text-slate">
            Nothing is charged now. We hold these dates for 24 hours and confirm by email or SMS.
          </p>
        </header>

        <Card className="flex flex-col gap-5">
          <div className="flex gap-4">
            <PropertyPhoto
              photo={property.photos[0] ?? null}
              title={property.title}
              sizes="112px"
              className="h-24 w-24 shrink-0 rounded-card-sm sm:h-28 sm:w-28"
            />
            <div className="flex min-w-0 flex-1 flex-col gap-1">
              <MonoLabel>{locationLabel(property.location)}</MonoLabel>
              <h2 className="m-0 font-sans text-subheading font-book uppercase leading-[1.2] text-ink">
                {property.title}
              </h2>
              <p className="m-0 font-mono text-body-sm text-ink">
                {stayRangeLabel(stay.checkIn, stay.checkOut)}
              </p>
              <p className="m-0 font-sans text-body-sm text-slate">
                {stayLengthLabel(quote.nights, property.kind)} · {guestsLabel(stay.guests ?? 1)}
              </p>
            </div>
          </div>

          <dl className="m-0 flex flex-col gap-2 border-t border-mortar pt-4">
            {quote.lineItems.map((item) => (
              <div key={item.kind} className="flex items-baseline justify-between gap-3">
                <dt className="m-0 font-sans text-body-sm text-slate">{item.label}</dt>
                <dd className="m-0 font-mono text-body-sm text-ink">
                  {money(item.amountMinor, quote.currency)}
                </dd>
              </div>
            ))}
            <div className="flex items-baseline justify-between gap-3 border-t border-mortar pt-2">
              <dt className="m-0 font-sans text-body font-medium text-ink">Total</dt>
              <dd className="m-0 font-mono text-body text-ink">
                {money(quote.totalMinor, quote.currency)}
              </dd>
            </div>
          </dl>

          {problem ? (
            <div className="flex flex-col gap-3">
              <p className="m-0 font-sans text-body-sm text-danger" aria-live="polite">
                {problem}
              </p>
              <ButtonLink
                as={Link}
                href={`/homes/${property.slug}`}
                variant="ghost"
                size="sm"
                className="self-start"
              >
                Change your dates
              </ButtonLink>
            </div>
          ) : (
            <p className="m-0 font-sans text-body-sm text-slate">
              Once we confirm, you pay securely from your booking page. The house rules are on{" "}
              <Link
                href={`/homes/${property.slug}`}
                className="font-medium text-clay underline underline-offset-4"
              >
                the apartment&apos;s page
              </Link>
              .
            </p>
          )}
        </Card>

        {problem ? null : (
          <>
            <Card className="flex flex-col gap-5">
              <SectionHeading as="h2" className="text-subheading">
                Your details
              </SectionHeading>
              <BookingForm
                propertySlug={property.slug}
                checkIn={stay.checkIn}
                checkOut={stay.checkOut}
                startTime={startTime}
                endTime={endTime}
                guests={stay.guests ?? 1}
                guestName={guestName}
                phone={phone}
                idempotencyKey={crypto.randomUUID()}
                experiences={experiences}
                currency={quote.currency}
                stayTotalMinor={quote.totalMinor}
              />
            </Card>
            <p className="m-0 font-sans text-body-sm text-slate">
              Checked dates:{" "}
              {sameDay
                ? `${dateLabel(stay.checkIn)}, ${startTime}–${endTime}`
                : `${dateLabel(stay.checkIn)} to ${dateLabel(stay.checkOut)}`}
              . You can change them on the {property.kind === "space" ? "space" : "apartment"}
              &apos;s page and send a new request.
            </p>
          </>
        )}
      </div>
    </div>
  );
}
