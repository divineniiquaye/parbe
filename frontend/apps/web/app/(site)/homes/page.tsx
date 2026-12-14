import type { Metadata } from "next";

import { type PropertyListCopy, PropertyListPage } from "../../../features/homes";

export const metadata: Metadata = {
  title: "Luxury Serviced Apartments in Accra — Ebaar Homes",
  description:
    "Private, design-led serviced apartments in Accra for short stays, hosted directly by Ebaar Homes.",
  alternates: { canonical: "/homes" },
  openGraph: {
    type: "website",
    siteName: "Ebaar Homes",
    title: "Luxury Serviced Apartments in Accra — Ebaar Homes",
    description:
      "Private, design-led serviced apartments in Accra for short stays, hosted directly by Ebaar Homes.",
    url: "/homes",
  },
};

const COPY: PropertyListCopy = {
  mono: "01 / Our apartments",
  title: "Our apartments",
  intro:
    "Private, design-led apartments in Accra. Pick your dates and we will hold them while we confirm.",
  emptyLabel: "APARTMENTS SOON",
  emptyBody: "Our apartments are being photographed. Check back soon, or contact us.",
  emptyFiltered:
    "No apartment matches those dates and that many guests. Try different dates, or contact us and we will help.",
  noun: "apartment",
  nounPlural: "apartments",
  filterButton: "Find apartments",
  filterAria: "Filter apartments",
  crossLink: { href: "/spaces", label: "Looking for a pool or an event space? Browse spaces" },
};

export default function HomesPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  return (
    <PropertyListPage kind="apartment" basePath="/homes" copy={COPY} searchParams={searchParams} />
  );
}
