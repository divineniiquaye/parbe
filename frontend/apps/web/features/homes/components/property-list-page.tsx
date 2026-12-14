import Link from "next/link";

import { ButtonLink, Card, DisplayHeading, EmptyState, isIsoDate, MonoLabel } from "@superhost/ui";
import type { PropertyKind, PublicPropertySummary } from "@superhost/validation";

import { publicApi } from "../../../lib/api";
import { dateLabel, guestsLabel } from "../../../lib/format";
import { HomesFilters, type HomesFilterValues } from "./homes-filters";
import { PropertyCard } from "./property-card";

export interface PropertyListCopy {
  mono: string;
  title: string;
  intro: string;
  emptyLabel: string;
  emptyBody: string;
  emptyFiltered: string;
  noun: string;
  nounPlural: string;
  filterButton: string;
  filterAria: string;
  crossLink: { href: string; label: string };
}

interface ListQuery {
  initial: HomesFilterValues;
  api: { checkIn?: string; checkOut?: string; guests?: number };
  notice: string | null;
}

const CONTACT_ACTION = (
  <ButtonLink as={Link} href="/contact" variant="ghost" size="sm">
    Contact us
  </ButtonLink>
);

function first(value: string | string[] | undefined): string | undefined {
  return Array.isArray(value) ? value[0] : value;
}

function readQuery(
  query: Record<string, string | string[] | undefined>,
  nounPlural: string,
): ListQuery {
  const checkIn = first(query.checkIn);
  const checkOut = first(query.checkOut);
  const rawGuests = Number(first(query.guests) ?? "1");
  const guests = Number.isInteger(rawGuests) && rawGuests >= 1 && rawGuests <= 50 ? rawGuests : 1;

  const today = new Date().toISOString().slice(0, 10);
  const both = checkIn !== undefined && checkOut !== undefined;
  const valid = both && isIsoDate(checkIn) && isIsoDate(checkOut) && checkOut > checkIn;
  const past = valid && checkIn < today;
  const stay = valid && !past ? { from: checkIn, to: checkOut } : null;
  const guestsOutOfRange =
    first(query.guests) !== undefined &&
    !(Number.isInteger(rawGuests) && rawGuests >= 1 && rawGuests <= 50);
  const notice = !both
    ? guestsOutOfRange
      ? "Choose between 1 and 50 guests; showing 1 guest."
      : null
    : !valid
      ? `Those dates are not a valid booking; showing all ${nounPlural}.`
      : past
        ? `Past dates are ignored; showing all ${nounPlural}.`
        : guestsOutOfRange
          ? "Choose between 1 and 50 guests; showing 1 guest."
          : null;

  return {
    initial: { stay, guests },
    notice,
    api: {
      checkIn: stay?.from,
      checkOut: stay?.to,
      guests: guests > 1 ? guests : undefined,
    },
  };
}

export async function PropertyListPage({
  kind,
  basePath,
  copy,
  searchParams,
}: {
  kind: PropertyKind;
  basePath: "/homes" | "/spaces";
  copy: PropertyListCopy;
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const query = readQuery(await searchParams, copy.nounPlural);
  const properties = await publicApi<{ data: PublicPropertySummary[] }>("/v1/public/properties", {
    query: { ...query.api, kind, sort: "recommended" },
    revalidate: 60,
  });
  const filtered = query.initial.stay !== null || query.initial.guests > 1;

  return (
    <div className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 py-10 md:px-6 md:py-16">
      <header className="flex flex-col gap-3">
        <MonoLabel>{copy.mono}</MonoLabel>
        <DisplayHeading as="h1" size="lg">
          {copy.title}
        </DisplayHeading>
        <p className="m-0 max-w-[62ch] font-sans text-subheading-lg text-slate">{copy.intro}</p>
        <Link
          href={copy.crossLink.href}
          className="inline-flex min-h-11 w-fit items-center font-sans text-body-sm font-medium text-clay underline underline-offset-4"
        >
          {copy.crossLink.label}
        </Link>
      </header>

      <Card className="mt-8">
        <HomesFilters
          key={`${query.api.checkIn ?? ""}|${query.api.checkOut ?? ""}|${query.initial.guests}`}
          initial={query.initial}
          today={new Date().toISOString().slice(0, 10)}
          basePath={basePath}
          buttonLabel={copy.filterButton}
          ariaLabel={copy.filterAria}
          unit={kind === "space" ? "day" : "night"}
        />
      </Card>

      {query.notice ? (
        <p
          role="status"
          className="mt-4 rounded-card-sm bg-mist p-3 font-sans text-body-sm text-slate"
        >
          {query.notice}
        </p>
      ) : null}

      <div className="mt-6 flex flex-wrap items-center justify-between gap-3">
        <p className="m-0 font-sans text-body-sm text-slate" aria-live="polite">
          {properties.data.length === 0 && !filtered
            ? `Our ${copy.nounPlural} are being prepared`
            : query.initial.stay
              ? `Free from ${dateLabel(query.initial.stay.from)} to ${dateLabel(query.initial.stay.to)}, ${guestsLabel(query.initial.guests)} · ${properties.data.length} ${properties.data.length === 1 ? copy.noun : copy.nounPlural}`
              : `${properties.data.length} ${properties.data.length === 1 ? copy.noun : copy.nounPlural} in Accra`}
        </p>
        {filtered ? (
          <Link
            href={basePath}
            className="inline-flex min-h-11 items-center font-sans text-body-sm font-medium text-clay underline underline-offset-4"
          >
            Clear filters
          </Link>
        ) : null}
      </div>

      {properties.data.length === 0 ? (
        <EmptyState
          className="mt-4"
          label={filtered ? "NOTHING MATCHES" : copy.emptyLabel}
          action={CONTACT_ACTION}
        >
          {filtered ? copy.emptyFiltered : copy.emptyBody}
        </EmptyState>
      ) : (
        <ul className="m-0 mt-4 grid list-none gap-6 p-0 sm:grid-cols-2 lg:grid-cols-3">
          {properties.data.map((property) => (
            <li key={property.slug} className="flex">
              <PropertyCard property={property} search={query.api} />
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
