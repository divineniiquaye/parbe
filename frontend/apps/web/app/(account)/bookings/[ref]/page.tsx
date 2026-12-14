import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";

import {
  ButtonLink,
  Card,
  DisplayHeading,
  MonoLabel,
  SectionHeading,
  StatusPill,
  Tag,
} from "@superhost/ui";
import type { GuestBooking, GuestBookingExperience } from "@superhost/validation";

import { BookingTimeline, CancelRequest } from "../../../../features/account";
import { LocalTime, PayNow } from "../../../../features/booking";
import { ApiError, guestApi } from "../../../../lib/api";
import {
  dateLabel,
  guestsLabel,
  locationLabel,
  money,
  stayLengthLabel,
  stayRangeLabel,
} from "../../../../lib/format";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Your booking — Ebaar Homes",
  robots: { index: false, follow: false },
};

async function loadBooking(ref: string): Promise<GuestBooking> {
  try {
    return await guestApi<GuestBooking>(`/v1/guest/bookings/${encodeURIComponent(ref)}`);
  } catch (error) {
    // Another guest's ref is a 404 in Rust; here it is a 404 page, never a hint.
    if (error instanceof ApiError && error.status === 404) notFound();
    throw error;
  }
}

function Detail({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <dt>
        <MonoLabel>{label}</MonoLabel>
      </dt>
      <dd className="m-0">{children}</dd>
    </div>
  );
}

const EXPERIENCE_STATUS: Record<GuestBookingExperience["status"], string> = {
  fixed: "Fixed price",
  pending: "Awaiting price",
  quoted: "Quoted",
  declined: "Declined",
};

function experienceStatusLabel(status: GuestBookingExperience["status"]): string {
  return EXPERIENCE_STATUS[status] ?? String(status);
}

function ExperienceRow({ item }: { item: GuestBookingExperience }) {
  return (
    <li className="flex items-start justify-between gap-4 border-t border-mortar pt-3 first:border-0 first:pt-0">
      <div className="flex min-w-0 flex-col gap-1">
        <p className="m-0 font-sans text-body font-medium text-ink">{item.title}</p>
        {item.note ? (
          <p className="m-0 whitespace-pre-line font-sans text-body-sm text-slate">{item.note}</p>
        ) : null}
        <p className="m-0 font-mono text-caption uppercase text-slate">
          {experienceStatusLabel(item.status)}
        </p>
      </div>
      <p className="m-0 shrink-0 font-mono text-body-sm text-ink">
        {item.priceMinor === null ? "PRICE ON REQUEST" : money(item.priceMinor, item.currency)}
      </p>
    </li>
  );
}

export default async function BookingPage({ params }: { params: Promise<{ ref: string }> }) {
  const { ref } = await params;
  const booking = await loadBooking(ref);

  const checkIn = booking.property.checkInTime.slice(0, 5);
  const checkOut = booking.property.checkOutTime.slice(0, 5);
  const address = booking.property.address;
  const closed = booking.status === "cancelled" || booking.status === "expired";

  return (
    <div className="mx-auto w-full max-w-[calc(var(--container-page)+3rem)] px-4 py-10 md:px-6 md:py-16">
      <div className="flex flex-col gap-6">
        <Link
          href="/bookings"
          className="inline-flex min-h-11 w-fit items-center font-sans text-body-sm font-medium text-clay underline underline-offset-4"
        >
          All my bookings
        </Link>

        <header className="flex flex-col gap-3">
          <div className="flex flex-wrap items-center gap-3">
            <MonoLabel>Ref {booking.ref}</MonoLabel>
            <StatusPill domain="guest.booking" status={booking.status} />
            {booking.payment.status === "awaiting_payment" ? (
              <Tag className="bg-sandy text-ink">Awaiting payment</Tag>
            ) : null}
            {booking.payment.status === "paid" ? (
              <Tag className="bg-ink text-paper">Paid</Tag>
            ) : null}
          </div>
          <DisplayHeading as="h1" size="md">
            {booking.property.title}
          </DisplayHeading>
          <p className="m-0 font-sans text-body-sm text-slate">
            {locationLabel(booking.property.location)}
          </p>
        </header>

        <div className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_360px] lg:items-start">
          <div className="flex flex-col gap-6">
            <Card className="flex flex-col gap-4">
              <SectionHeading as="h2" className="text-subheading">
                Progress
              </SectionHeading>
              <BookingTimeline
                status={booking.status}
                cancelledBy={booking.cancelledBy}
                cancelReason={booking.cancelReason}
                paymentStatus={booking.payment.status}
              />
            </Card>

            <Card className="flex flex-col gap-5">
              <SectionHeading as="h2" className="text-subheading">
                Your stay
              </SectionHeading>
              <dl className="m-0 grid gap-5 sm:grid-cols-2">
                <Detail label="Dates">
                  <span className="font-mono text-body text-ink">
                    {booking.sameDay
                      ? dateLabel(booking.checkIn)
                      : stayRangeLabel(booking.checkIn, booking.checkOut)}
                  </span>
                </Detail>
                {booking.startTime && booking.endTime ? (
                  <Detail label={booking.sameDay ? "Time" : "Arrival and departure"}>
                    <span className="font-mono text-body text-ink">
                      {booking.sameDay
                        ? `${booking.startTime}–${booking.endTime}`
                        : `${booking.startTime} · ${booking.endTime}`}
                    </span>
                  </Detail>
                ) : null}
                <Detail label={booking.property.kind === "space" ? "Days" : "Nights"}>
                  <span className="font-mono text-body text-ink">
                    {stayLengthLabel(booking.nights, booking.property.kind)}
                  </span>
                </Detail>
                <Detail label="Guests">
                  <span className="font-sans text-body text-ink">
                    {guestsLabel(booking.guestCount)}
                  </span>
                </Detail>
                <Detail label="Total">
                  <span className="font-mono text-body text-ink">
                    {money(booking.totalMinor, booking.currency)}
                  </span>
                </Detail>
                <Detail label="Check-in">
                  <span className="font-mono text-body text-ink">from {checkIn}</span>
                </Detail>
                <Detail label="Check-out">
                  <span className="font-mono text-body text-ink">by {checkOut}</span>
                </Detail>
              </dl>
              {booking.notes.trim() ? (
                <div className="border-t border-mortar pt-4">
                  <MonoLabel>Your notes</MonoLabel>
                  <p className="m-0 mt-1 whitespace-pre-line font-sans text-body-sm text-slate">
                    {booking.notes}
                  </p>
                </div>
              ) : null}
            </Card>

            {booking.experiences.length > 0 ? (
              <Card className="flex flex-col gap-4">
                <SectionHeading as="h2" className="text-subheading">
                  Experiences
                </SectionHeading>
                <ul className="m-0 flex list-none flex-col gap-3 p-0">
                  {booking.experiences.map((item) => (
                    <ExperienceRow key={item.id} item={item} />
                  ))}
                </ul>
              </Card>
            ) : null}

            <Card className="flex flex-col gap-3">
              <SectionHeading as="h2" className="text-subheading">
                Address
              </SectionHeading>
              {address ? (
                <address className="m-0 font-sans text-body not-italic text-ink">
                  {address.line1}
                  <br />
                  {address.city}
                  {address.postalCode ? (
                    <>
                      <br />
                      {address.postalCode}
                    </>
                  ) : null}
                </address>
              ) : closed ? (
                <p className="m-0 font-sans text-body-sm text-slate">
                  This request is closed, so there is no stay address.
                </p>
              ) : (
                <p className="m-0 font-sans text-body-sm text-slate">
                  The exact address appears here once we confirm your stay. We will also send it by
                  email or SMS.
                </p>
              )}
            </Card>
          </div>

          <div className="flex flex-col gap-6">
            <Card tone="paper" className="flex flex-col gap-4">
              <SectionHeading as="h2" className="text-subheading">
                Payment
              </SectionHeading>
              <p className="m-0 flex items-baseline justify-between gap-3">
                <span className="font-sans text-body-sm text-slate">Total</span>
                <span className="font-mono text-subheading text-ink">
                  {money(booking.totalMinor, booking.currency)}
                </span>
              </p>
              {!closed && booking.experiencesPending ? (
                <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-ink">
                  We are confirming the price of your experiences. We will let you know before you
                  pay.
                </p>
              ) : null}
              {closed ? (
                <p className="m-0 font-sans text-body-sm text-slate">
                  This request is closed. No payment is due.
                </p>
              ) : booking.payment.status === "awaiting_payment" ? (
                <>
                  <p className="m-0 font-sans text-body-sm text-slate">
                    Pay {money(booking.totalMinor, booking.currency)} to secure your stay. Card and
                    mobile money are handled by Paystack.
                  </p>
                  <PayNow
                    bookingRef={booking.ref}
                    amountLabel={money(booking.totalMinor, booking.currency)}
                    disabled={booking.experiencesPending}
                    reason="We are confirming the price of your experiences."
                  />
                  <p className="m-0 font-sans text-body-sm text-slate">
                    We never see or store your card details.
                  </p>
                </>
              ) : booking.payment.status === "paid" ? (
                <p className="m-0 font-sans text-body-sm text-slate">Paid. Your stay is secure.</p>
              ) : booking.status === "confirmed" || booking.status === "checked_in" ? (
                <p className="m-0 font-sans text-body-sm text-slate">
                  Payment is arranged with us; nothing was charged online.
                </p>
              ) : (
                <p className="m-0 font-sans text-body-sm text-slate">
                  Nothing is charged now. We send payment details after we confirm your stay.
                </p>
              )}
              {booking.status === "tentative" && booking.holdExpiresAt ? (
                <p className="m-0 border-t border-mortar pt-4 font-sans text-body-sm text-slate">
                  We hold these dates until{" "}
                  <LocalTime iso={booking.holdExpiresAt} className="font-mono text-ink" /> (Ghana
                  time). We answer within 24 hours.
                </p>
              ) : null}
            </Card>

            {booking.payment.status === "paid" ? (
              <Card className="flex flex-col items-start gap-3">
                <SectionHeading as="h2" className="text-subheading">
                  Refunds
                </SectionHeading>
                <p className="m-0 font-sans text-body-sm text-slate">
                  Before check-in, a refund is full. After check-in, a refund is not automatic: send
                  us a detailed reason and we may approve 60% of what you paid.
                </p>
                <div className="flex flex-wrap gap-2">
                  <ButtonLink as={Link} href="/refund-policy" variant="ghost" size="sm">
                    Read the refund policy
                  </ButtonLink>
                  <ButtonLink as={Link} href="/contact?subject=Refund%20request" size="sm">
                    Request a refund
                  </ButtonLink>
                </div>
              </Card>
            ) : null}

            {booking.canCancel ? (
              <Card className="flex flex-col items-start gap-3">
                <SectionHeading as="h2" className="text-subheading">
                  Change your mind?
                </SectionHeading>
                <p className="m-0 font-sans text-body-sm text-slate">
                  Requests can be cancelled any time before we confirm. After that, contact us.
                </p>
                <CancelRequest bookingRef={booking.ref} />
              </Card>
            ) : null}

            <Card tone="mist" size="sm" className="flex flex-col gap-3">
              <h2 className="m-0 font-sans text-subheading font-medium text-ink">Need help?</h2>
              <p className="m-0 font-sans text-body-sm text-slate">
                We answer questions about this stay by email.
              </p>
              <ButtonLink as={Link} href="/contact" variant="ghost" size="sm">
                Contact us
              </ButtonLink>
            </Card>
          </div>
        </div>
      </div>
    </div>
  );
}
