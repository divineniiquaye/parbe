import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";

import {
  GuestActions,
  GuestChats,
  GuestContactLine,
  type GuestDetail,
  GuestLikelihoodCard,
  GuestReservations,
  GuestRestrictionHistory,
  GuestStatTiles,
  type Restriction,
} from "@/features/guests";
import { lookupGuest } from "@/features/guests/server";
import { type Crumb, ForbiddenState, PageHeader } from "@/features/shell";
import { formatDate, todayIn } from "@/lib/dates";
import { getOrg, getOrgContext } from "@/lib/org";
import { canSeeGuests } from "@/lib/roles";
import { ButtonLink, EmptyState, MonoLabel, StatusPill } from "@superhost/ui";
import { guestKey } from "@superhost/validation";

// Constant element: react-perf (jsx-no-jsx-as-prop) flags JSX built inside the render.
const BACK_TO_GUESTS = (
  <ButtonLink as={Link} href="/guests" variant="ghost" size="sm">
    Back to guests
  </ButtonLink>
);

function guestCrumbs(name: string): Crumb[] {
  return [{ label: "Guests", href: "/guests" }, { label: name }];
}

function activeRestriction(guest: GuestDetail): Restriction | null {
  return guest.restrictions.find((restriction) => restriction.active) ?? null;
}

export async function generateMetadata({
  params,
}: {
  params: Promise<{ id: string }>;
}): Promise<Metadata> {
  const { id } = await params;
  if (!guestKey.safeParse(id).success) return { title: "Guest" };
  const context = await getOrgContext();
  if (!canSeeGuests(context.role)) return { title: "Guest" };
  const lookup = await lookupGuest(id);
  return { title: lookup.kind === "found" ? lookup.guest.name : "Guest" };
}

function renderActions(key: string, today: string, active: Restriction | null) {
  return <GuestActions guestKey={key} today={today} activeRestrictionId={active?.id ?? null} />;
}

function GuestHeaderPills({ guest, active }: { guest: GuestDetail; active: Restriction | null }) {
  return (
    <div className="mb-4 flex flex-wrap items-center gap-2">
      <MonoLabel>{guest.kind === "registered" ? "Registered" : "Contact"}</MonoLabel>
      <StatusPill domain="guest.restriction" status={active?.kind ?? "none"} />
      {active ? (
        <MonoLabel>
          {active.kind === "suspended" && active.untilOn
            ? `Until ${formatDate(active.untilOn)}`
            : "No end date"}
        </MonoLabel>
      ) : null}
    </div>
  );
}

export default async function GuestPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  if (!guestKey.safeParse(id).success) notFound();

  const context = await getOrgContext();
  if (!canSeeGuests(context.role)) {
    return (
      <>
        <PageHeader crumbs={guestCrumbs("Guest")} title="Guest" />
        <ForbiddenState what="guests" />
      </>
    );
  }

  const [org, lookup] = await Promise.all([getOrg(), lookupGuest(id)]);
  if (lookup.kind === "forbidden") {
    return (
      <>
        <PageHeader crumbs={guestCrumbs("Guest")} title="Guest" />
        <ForbiddenState what="guests" />
      </>
    );
  }
  if (lookup.kind === "missing") {
    return (
      <>
        <PageHeader crumbs={guestCrumbs("Guest")} title="Guest" />
        <EmptyState label="Guest not found" action={BACK_TO_GUESTS}>
          That guest does not exist, or you cannot see them.
        </EmptyState>
      </>
    );
  }

  const guest = lookup.guest;
  const active = activeRestriction(guest);
  const today = todayIn(org.timezone);

  return (
    <>
      <PageHeader
        crumbs={guestCrumbs(guest.name)}
        title={guest.name}
        actions={renderActions(guest.id, today, active)}
      />

      <GuestHeaderPills guest={guest} active={active} />
      <GuestContactLine guest={guest} timeZone={org.timezone} />

      <div className="grid grid-cols-[minmax(0,1fr)] gap-6 xl:grid-cols-[minmax(0,1fr)_360px]">
        <div className="flex min-w-0 flex-col gap-6">
          <GuestStatTiles guest={guest} stats={guest.stats} />
          <GuestReservations reservations={guest.reservations} />
          <GuestChats conversations={guest.conversations} timeZone={org.timezone} />
        </div>
        <aside aria-label="Estimate and restrictions" className="flex min-w-0 flex-col gap-6">
          <GuestLikelihoodCard likelihood={guest.likelihood} />
          <GuestRestrictionHistory restrictions={guest.restrictions} timeZone={org.timezone} />
        </aside>
      </div>
    </>
  );
}
