import type { Metadata } from "next";

import { type PropertyListCopy, PropertyListPage } from "../../../features/homes";

export const metadata: Metadata = {
  title: "Event Spaces, Pools and Venues in Accra — Ebaar Homes",
  description:
    "Book a pool, garden or event space in Accra directly with Ebaar Homes. Pick your dates, send a request and pay securely once we confirm.",
  alternates: { canonical: "/spaces" },
  openGraph: {
    type: "website",
    siteName: "Ebaar Homes",
    title: "Event Spaces, Pools and Venues in Accra — Ebaar Homes",
    description:
      "Book a pool, garden or event space in Accra directly with Ebaar Homes. Pick your dates, send a request and pay securely once we confirm.",
    url: "/spaces",
  },
};

const COPY: PropertyListCopy = {
  mono: "02 / Our spaces",
  title: "Spaces for the occasion",
  intro:
    "A pool, a garden, a room for the event. Book the space directly with the team that prepares it.",
  emptyLabel: "SPACES SOON",
  emptyBody: "Our bookable spaces are being prepared. Check back soon, or contact us.",
  emptyFiltered:
    "No space matches those dates and that many guests. Try different dates, or contact us and we will help.",
  noun: "space",
  nounPlural: "spaces",
  filterButton: "Find spaces",
  filterAria: "Filter spaces",
  crossLink: { href: "/homes", label: "Looking for an apartment? Browse apartments" },
};

export default function SpacesPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  return (
    <PropertyListPage kind="space" basePath="/spaces" copy={COPY} searchParams={searchParams} />
  );
}
