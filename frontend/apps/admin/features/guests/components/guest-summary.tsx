import Link from "next/link";
import type { ReactNode } from "react";

import { formatDate, formatInstant } from "@/lib/dates";
import { formatMoney } from "@/lib/money";
import {
  Card,
  MonoLabel,
  SectionHeading,
  StatTile,
  StatusPill,
  Table,
  TCell,
  THead,
  TRow,
} from "@superhost/ui";

import { formatSeenOn, pointsLabel } from "../format";
import type {
  ConversationRef,
  GuestBase,
  GuestLikelihoodDetail,
  GuestReservation,
  GuestStats,
  MoneyAmount,
  Restriction,
} from "../types";

/*
 * The guest page's read-only blocks (design-tokens.md §8.8): the contact line, stat tiles, the
 * reservations table, chats, the likelihood card and the restriction history. Server components;
 * every date is formatted in the org timezone.
 */

const TILE_GRID =
  "grid grid-cols-[minmax(0,1fr)] gap-4 sm:grid-cols-[repeat(2,minmax(0,1fr))] xl:grid-cols-[repeat(3,minmax(0,1fr))]";
const CARD_HEADING = "text-subheading-lg md:text-subheading-lg";

function DetailField({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="min-w-0">
      <dt className="font-mono text-caption uppercase text-slate">{label}</dt>
      <dd className="m-0 mt-1 break-words font-sans text-body-sm text-ink">{children}</dd>
    </div>
  );
}

export function ContactValue({ value, verified }: { value: string | null; verified: boolean }) {
  if (!value) return <span className="text-slate">Not set</span>;
  return (
    <span className="inline-flex flex-wrap items-center gap-1.5">
      <span className="break-words">{value}</span>
      {verified ? (
        <span className="inline-flex items-center text-slate">
          <svg aria-hidden="true" viewBox="0 0 24 24" width="14" height="14" fill="none">
            <circle cx="12" cy="12" r="9" stroke="currentColor" strokeWidth="1.5" />
            <path
              d="m8.5 12.2 2.4 2.4 4.6-4.9"
              stroke="currentColor"
              strokeWidth="1.5"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </svg>
          <span className="sr-only">Verified</span>
        </span>
      ) : null}
    </span>
  );
}

export function GuestContactLine({ guest, timeZone }: { guest: GuestBase; timeZone: string }) {
  return (
    <dl className="mb-6 grid grid-cols-[minmax(0,1fr)] gap-x-6 gap-y-4 rounded-card-sm bg-paper p-5 sm:grid-cols-[repeat(2,minmax(0,1fr))] xl:grid-cols-[repeat(5,minmax(0,1fr))]">
      <DetailField label="Email">
        <ContactValue value={guest.email} verified={guest.emailVerified} />
      </DetailField>
      <DetailField label="Phone">
        <ContactValue value={guest.phone} verified={guest.phoneVerified} />
      </DetailField>
      <DetailField label="First seen">{formatSeenOn(guest.firstSeenAt, timeZone)}</DetailField>
      <DetailField label="Last seen">{formatSeenOn(guest.lastSeenAt, timeZone)}</DetailField>
      <DetailField label="Last stay">
        {guest.lastStayOn ? formatDate(guest.lastStayOn) : "No completed stay"}
      </DetailField>
    </dl>
  );
}

function moneyValue(amounts: MoneyAmount[]): ReactNode {
  if (amounts.length === 0) return "—";
  return amounts.map((amount) => (
    <span key={amount.currency} className="block">
      {formatMoney(amount.amountMinor, amount.currency)}
    </span>
  ));
}

function ratingValue(ratings: GuestStats["ratingsGiven"]): string {
  return ratings.average === null ? "—" : ratings.average.toFixed(1);
}

function ratingSub(ratings: GuestStats["ratingsGiven"]): string {
  if (ratings.count === 0) return "No reviews yet";
  return `${ratings.count} ${ratings.count === 1 ? "review" : "reviews"} given`;
}

export function GuestStatTiles({ guest, stats }: { guest: GuestBase; stats: GuestStats }) {
  return (
    <div className={TILE_GRID}>
      <StatTile label="Bookings" value={String(guest.bookings)} mono />
      <StatTile label="Completed stays" value={String(guest.completedStays)} mono />
      <StatTile label="Nights" value={String(stats.nights)} mono />
      <StatTile
        label="Paid"
        value={moneyValue(stats.paidSpend)}
        sub={stats.refunded.length > 0 ? "Net of recorded refunds" : undefined}
        mono
      />
      <StatTile label="Upcoming" value={String(guest.upcoming)} mono />
      <StatTile
        label="Average rating given"
        value={ratingValue(stats.ratingsGiven)}
        sub={ratingSub(stats.ratingsGiven)}
        mono
      />
    </div>
  );
}

export function GuestReservations({ reservations }: { reservations: GuestReservation[] }) {
  return (
    <Card size="sm" className="flex min-w-0 flex-col gap-4">
      <SectionHeading as="h2" className={CARD_HEADING}>
        Reservations
      </SectionHeading>
      {reservations.length === 0 ? (
        <p className="m-0 font-sans text-body-sm text-slate">No reservations yet.</p>
      ) : (
        <Table label="Reservations">
          <THead>
            <TRow>
              <TCell header className="xl:w-full">
                Property
              </TCell>
              <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                Dates
              </TCell>
              <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                Ref
              </TCell>
              <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                Status
              </TCell>
              <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
                Total
              </TCell>
            </TRow>
          </THead>
          <tbody>
            {reservations.map((reservation) => (
              <TRow key={reservation.id}>
                <TCell label="Property" className="py-0 xl:w-full">
                  <Link
                    href={`/reservations/${reservation.id}`}
                    className="inline-flex min-h-11 items-center font-medium text-ink underline-offset-4 hover:underline"
                  >
                    {reservation.propertyName}
                  </Link>
                </TCell>
                <TCell label="Dates" className="font-mono xl:w-[1%] xl:whitespace-nowrap">
                  <span className="xl:whitespace-nowrap">{formatDate(reservation.checkIn)}</span> to{" "}
                  <span className="xl:whitespace-nowrap">{formatDate(reservation.checkOut)}</span>
                </TCell>
                <TCell label="Ref" className="font-mono xl:w-[1%] xl:whitespace-nowrap">
                  {reservation.bookingRef ?? "—"}
                </TCell>
                <TCell label="Status" className="xl:w-[1%] xl:whitespace-nowrap">
                  <div className="flex flex-wrap items-center gap-2">
                    <StatusPill
                      domain="reservation.status"
                      status={reservation.status}
                      source={reservation.source}
                    />
                    {reservation.source !== "manual" ? (
                      <StatusPill domain="calendar.source" status={reservation.source} />
                    ) : null}
                  </div>
                </TCell>
                <TCell label="Total" className="xl:w-[1%] xl:whitespace-nowrap">
                  <span className="font-mono">
                    {reservation.totalMinor !== null && reservation.currency
                      ? formatMoney(reservation.totalMinor, reservation.currency)
                      : "—"}
                  </span>
                </TCell>
              </TRow>
            ))}
          </tbody>
        </Table>
      )}
    </Card>
  );
}

export function GuestChats({
  conversations,
  timeZone,
}: {
  conversations: ConversationRef[];
  timeZone: string;
}) {
  return (
    <Card size="sm" className="flex min-w-0 flex-col gap-4">
      <SectionHeading as="h2" className={CARD_HEADING}>
        Chats
      </SectionHeading>
      {conversations.length === 0 ? (
        <p className="m-0 font-sans text-body-sm text-slate">No conversations.</p>
      ) : (
        <ul className="m-0 flex list-none flex-col p-0">
          {conversations.map((conversation) => (
            <li
              key={conversation.id}
              className="flex flex-wrap items-center justify-between gap-3 border-b border-mortar py-3 last:border-b-0"
            >
              <StatusPill domain="chat.conversation" status={conversation.status} />
              <MonoLabel>{formatInstant(conversation.lastMessageAt, timeZone)}</MonoLabel>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}

export function GuestLikelihoodCard({ likelihood }: { likelihood: GuestLikelihoodDetail }) {
  return (
    <Card size="sm" className="flex min-w-0 flex-col gap-4">
      <SectionHeading as="h2" className={CARD_HEADING}>
        Likelihood to book again
      </SectionHeading>
      <p className="m-0 flex flex-wrap items-baseline gap-2">
        <span className="font-mono text-[40px] leading-none text-ink">{likelihood.score}</span>
        <span className="font-mono text-body text-slate">/ 100</span>
      </p>
      <StatusPill domain="guest.likelihood" status={likelihood.level} className="w-fit" />
      <ul className="m-0 flex list-none flex-col gap-2 p-0">
        {likelihood.reasons.map((reason) => (
          <li key={reason.code} className="flex gap-2 font-sans text-body-sm text-ink">
            <span className="shrink-0 font-mono text-slate">{pointsLabel(reason.points)}</span>
            <span>{reason.text}</span>
          </li>
        ))}
      </ul>
      <p className="m-0 border-t border-mortar pt-4 font-sans text-body-sm text-slate">
        A simple estimate from this guest&apos;s history. Use it as a hint, not a decision.
      </p>
    </Card>
  );
}

function restrictionState(restriction: Restriction): string {
  if (restriction.active) return "Active";
  if (restriction.liftedAt) return "Lifted";
  return "Ended";
}

export function GuestRestrictionHistory({
  restrictions,
  timeZone,
}: {
  restrictions: Restriction[];
  timeZone: string;
}) {
  return (
    <Card size="sm" className="flex min-w-0 flex-col gap-4">
      <SectionHeading as="h2" className={CARD_HEADING}>
        Restriction history
      </SectionHeading>
      {restrictions.length === 0 ? (
        <p className="m-0 font-sans text-body-sm text-slate">No restrictions.</p>
      ) : (
        <ul className="m-0 flex list-none flex-col gap-4 p-0">
          {restrictions.map((restriction) => (
            <li
              key={restriction.id}
              className="flex flex-col gap-2 border-b border-mortar pb-4 last:border-b-0 last:pb-0"
            >
              <div className="flex flex-wrap items-center gap-2">
                <StatusPill domain="guest.restriction" status={restriction.kind} />
                <MonoLabel>{restrictionState(restriction)}</MonoLabel>
              </div>
              {restriction.untilOn ? (
                <p className="m-0 font-mono text-caption uppercase text-slate">
                  Until {formatDate(restriction.untilOn)}
                </p>
              ) : null}
              <p className="m-0 font-sans text-body-sm text-ink">{restriction.reason}</p>
              <p className="m-0 font-sans text-caption text-slate">
                Added by {restriction.createdBy.name} on{" "}
                {formatInstant(restriction.createdAt, timeZone)}
              </p>
              {restriction.liftedAt ? (
                <p className="m-0 font-sans text-caption text-slate">
                  Lifted by {restriction.liftedBy?.name ?? "the team"} on{" "}
                  {formatInstant(restriction.liftedAt, timeZone)}
                  {restriction.liftReason ? ` — ${restriction.liftReason}` : ""}
                </p>
              ) : null}
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}
