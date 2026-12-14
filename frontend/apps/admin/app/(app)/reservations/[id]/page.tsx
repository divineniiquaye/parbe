import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";

import { ReservationExperiences } from "@/features/experiences";
import {
  canSeePayments,
  HoldCountdown,
  PAYMENTS_FORBIDDEN_MESSAGE,
  ReservationActions,
  ReservationForm,
  ReservationPaymentsCard,
  ReservationReviewCard,
  RestrictionNotice,
  updateReservationAction,
} from "@/features/reservations";
import {
  lookupReservation,
  lookupReservationPayments,
  lookupReservationReview,
} from "@/features/reservations/server";
import { type Crumb, ForbiddenState, PageHeader } from "@/features/shell";
import { bindFirst } from "@/lib/bind";
import { formatDate } from "@/lib/dates";
import { formatMoney } from "@/lib/money";
import { getOrg, getOrgContext } from "@/lib/org";
import { canManage, canOperateStays, canSeeCleaning, canSeeReviews } from "@/lib/roles";
import { Card, EmptyState, MonoLabel, SectionHeading, StatusPill, Tag } from "@superhost/ui";
import { type PaymentStatus, uuid } from "@superhost/validation";

export async function generateMetadata({
  params,
}: {
  params: Promise<{ id: string }>;
}): Promise<Metadata> {
  const { id } = await params;
  if (!uuid.safeParse(id).success) return { title: "Stay" };
  // Roles that may not open stays get the generic title and no fetch, the same as the page.
  const context = await getOrgContext();
  if (!canOperateStays(context.role)) return { title: "Stay" };
  const lookup = await lookupReservation(id);
  return { title: lookup.kind === "found" ? `${lookup.stay.guestName} stay` : "Stay" };
}

function reservationCrumbs(guestName: string): Crumb[] {
  return [{ label: "Reservations", href: "/reservations" }, { label: guestName }];
}

function renderActions(
  reservation: Parameters<typeof ReservationActions>[0]["reservation"],
  role: Parameters<typeof ReservationActions>[0]["role"],
) {
  return <ReservationActions reservation={reservation} role={role} />;
}

function ForbiddenStay() {
  return (
    <>
      <PageHeader crumbs={reservationCrumbs("Stay")} title="Stay" />
      <ForbiddenState what="reservations" />
    </>
  );
}

export default async function ReservationPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  if (!uuid.safeParse(id).success) notFound();

  // The role is checked before the stay is fetched, so a cleaner or maintenance user never calls
  // an endpoint they cannot use and gets the forbidden state rather than the error boundary.
  // Support opens the stay to confirm, decline and check in or out, but never edits it.
  const context = await getOrgContext();
  if (!canOperateStays(context.role)) return <ForbiddenStay />;
  const manager = canManage(context.role);

  const lookup = await lookupReservation(id);
  if (lookup.kind === "forbidden") return <ForbiddenStay />;
  if (lookup.kind === "missing") {
    return (
      <>
        <PageHeader crumbs={reservationCrumbs("Stay")} title="Not found" />
        <EmptyState label="Not found" action={null}>
          That stay does not exist, or you cannot see it.{" "}
          <Link
            href="/reservations"
            className="inline-flex min-h-11 items-center underline underline-offset-4"
          >
            Back to reservations
          </Link>
        </EmptyState>
      </>
    );
  }

  const stay = lookup.stay;
  const [org, review, payments] = await Promise.all([
    getOrg(),
    canSeeReviews(context.role) ? lookupReservationReview(stay.id) : null,
    canSeePayments(context.role) ? lookupReservationPayments(stay.id) : null,
  ]);

  return (
    <>
      <PageHeader
        crumbs={reservationCrumbs(stay.guestName)}
        title={stay.guestName}
        actions={renderActions(stay, context.role)}
      />

      <RestrictionNotice kind={stay.guestRestriction} className="mb-6" />

      <div className="grid grid-cols-[minmax(0,1fr)] gap-6 xl:grid-cols-[minmax(0,1fr)_360px]">
        <Card size="sm" className="flex h-fit min-w-0 flex-col gap-5 xl:order-last">
          <div className="flex flex-wrap items-center gap-2">
            <StatusPill domain="reservation.status" status={stay.status} source={stay.source} />
            {stay.source !== "manual" ? (
              <StatusPill domain="calendar.source" status={stay.source} />
            ) : null}
            <Tag>{stay.channel}</Tag>
          </div>
          <dl className="m-0 grid gap-x-6 gap-y-5 sm:grid-cols-[repeat(2,minmax(0,1fr))]">
            <Field label="Property">
              <Link
                href={`/properties/${stay.propertyId}`}
                className="inline-flex min-h-11 items-center underline underline-offset-4"
              >
                {stay.propertyName}
              </Link>
            </Field>
            <Field label="Dates">
              {stay.sameDay
                ? `${formatDate(stay.checkIn)} · ${stay.startTime ?? "—"}–${stay.endTime ?? "—"}`
                : `${formatDate(stay.checkIn)} to ${formatDate(stay.checkOut)} · ${stay.nights} nights`}
            </Field>
            <Field label="Guests">{stay.guestCount}</Field>
            <Field label="Total">
              {stay.totalMinor !== null && stay.currency
                ? formatMoney(stay.totalMinor, stay.currency)
                : "Not set"}
            </Field>
            {stay.cancelReason ? (
              <Field label="Cancellation reason">{stay.cancelReason}</Field>
            ) : null}
            <Field label="Payment">{paymentLabel(stay.paymentStatus)}</Field>
            {stay.source === "website" ? (
              <>
                <Field label="Booking ref">
                  <span className="font-mono">{stay.bookingRef ?? "—"}</span>
                </Field>
                <Field label="Hold">
                  {stay.status === "tentative" ? (
                    <HoldCountdown holdExpiresAt={stay.holdExpiresAt} />
                  ) : (
                    "—"
                  )}
                </Field>
              </>
            ) : null}
            <Field label={stay.source === "website" ? "Verified email" : "Email"}>
              {stay.guestEmail ?? "Not set"}
            </Field>
            <Field label={stay.source === "website" ? "Verified phone" : "Phone"}>
              {stay.guestPhone ?? "Not set"}
            </Field>
          </dl>
          {stay.source === "website" ? (
            <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
              These are the guest&apos;s verified account details. The confirmation, or the reason
              when you decline, goes to them here.
            </p>
          ) : null}
          {stay.cleaningTaskId && canSeeCleaning(context.role) ? (
            <Link
              href={`/cleaning/${stay.cleaningTaskId}`}
              className="inline-flex min-h-11 items-center font-sans text-body-sm font-medium text-ink underline underline-offset-4"
            >
              Open the turnover cleaning
            </Link>
          ) : null}
        </Card>

        <div className="flex min-w-0 flex-col gap-6">
          {manager ? (
            <Card size="sm" className="flex min-w-0 flex-col gap-5">
              <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
                Edit stay
              </SectionHeading>
              <ReservationForm
                key={stay.updatedAt}
                mode="edit"
                reservation={stay}
                action={bindFirst(updateReservationAction, stay.id)}
              />
            </Card>
          ) : null}

          {stay.experiences.length > 0 ? (
            <ReservationExperiences
              reservationId={stay.id}
              status={stay.status}
              paymentStatus={stay.paymentStatus}
              experiences={stay.experiences}
              experiencesPending={stay.experiencesPending}
              role={context.role}
            />
          ) : null}

          {review ? (
            <ReservationReviewCard reservationId={stay.id} data={review} timeZone={org.timezone} />
          ) : null}

          {payments ? (
            payments.kind === "found" ? (
              <ReservationPaymentsCard payments={payments.payments} timeZone={org.timezone} />
            ) : (
              <Card size="sm">
                <p className="m-0 font-sans text-body-sm text-slate">
                  {PAYMENTS_FORBIDDEN_MESSAGE}
                </p>
              </Card>
            )
          ) : null}
        </div>
      </div>
    </>
  );
}

function paymentLabel(status: PaymentStatus): string {
  switch (status) {
    case "awaiting_payment":
      return "Awaiting payment";
    case "paid":
      return "Paid";
    case "refunded":
      return "Refunded";
    case "pending":
      return "Payment pending";
    case "not_required":
      return "Not required";
  }
}

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <dt>
        <MonoLabel>{label}</MonoLabel>
      </dt>
      <dd className="m-0 min-w-0 break-words font-sans text-body text-ink">{children}</dd>
    </div>
  );
}
