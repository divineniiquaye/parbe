import type { Metadata } from "next";
import Link from "next/link";

import {
  ContactDetails,
  LegalPage,
  type LegalSection,
  pageMetadata,
} from "../../../features/marketing";

export const metadata: Metadata = pageMetadata({
  path: "/refund-policy",
  title: "Refund policy — Ebaar Homes",
  description:
    "Cancellation periods, refund amounts and how to request a refund for short-stay accommodation managed by Ebaar Homes in Accra.",
});

// The table's scroll box is a named, keyboard-reachable region (axe scrollable-region-focusable), so it
// takes tabIndex 0 as packages/ui/src/table.tsx does. That is the one rule this file turns off.
/* oxlint-disable jsx-a11y/no-noninteractive-tabindex */

// Constants at module scope: react-perf (jsx-no-new-array-as-prop) flags fresh literals per render.
const LINK = "font-medium text-clay underline underline-offset-4";
const TABLE_HEAD = "border-b border-taupe py-3 pr-4 text-left font-medium text-ink";
const TABLE_CELL = "border-b border-taupe py-3 pr-4 align-top";

// The owner's text (Refund and Cancellation Policy), copied verbatim. The cancellation table is the
// owner's; the conflict with data-model.md §9.4.1 is in docs/status/requests-L12.md.
const SECTIONS: LegalSection[] = [
  {
    heading: "1. Introduction",
    body: (
      <p className="m-0">
        This Refund and Cancellation Policy governs accommodation cancellations, booking
        modifications, refunds and other payment-related matters concerning short-stay accommodation
        managed by Ebaar Homes. By confirming a reservation, guests agree to the applicable
        cancellation and refund conditions disclosed at the time of booking.
      </p>
    ),
  },
  {
    heading: "2. Standard Booking Cancellation Policy",
    body: (
      <>
        <p className="m-0">
          Refund eligibility shall be determined by the time remaining before the scheduled
          check-in.
        </p>
        {/* A real table: header cells name each column; the box scrolls sideways on narrow screens. */}
        <div
          role="region"
          aria-label="Cancellation table"
          tabIndex={0}
          className="min-w-0 max-w-full overflow-x-auto rounded-card focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-clay"
        >
          <table className="w-full min-w-[24rem] border-collapse font-sans text-body text-slate">
            <thead>
              <tr>
                <th scope="col" className={TABLE_HEAD}>
                  Cancellation period
                </th>
                <th scope="col" className={TABLE_HEAD}>
                  Accommodation refund
                </th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td className={TABLE_CELL}>7 days or more before check-in</td>
                <td className={TABLE_CELL}>100%</td>
              </tr>
              <tr>
                <td className={TABLE_CELL}>3 days to less than 7 days</td>
                <td className={TABLE_CELL}>75%</td>
              </tr>
              <tr>
                <td className={TABLE_CELL}>24 hours to less than 3 days</td>
                <td className={TABLE_CELL}>50%</td>
              </tr>
              <tr>
                <td className={TABLE_CELL}>Less than 24 hours</td>
                <td className={TABLE_CELL}>0%</td>
              </tr>
              <tr>
                <td className={TABLE_CELL}>No-show</td>
                <td className={TABLE_CELL}>0%</td>
              </tr>
            </tbody>
          </table>
        </div>
        <p className="m-0">
          Cancellation periods shall be calculated using the property's local time and scheduled
          check-in time. Any cancellation charges shall remain subject to applicable law.
        </p>
      </>
    ),
  },
  {
    heading: "3. Non-Refundable Reservations",
    body: (
      <p className="m-0">
        Certain promotional, discounted or special-rate reservations may be classified as
        non-refundable. The non-refundable nature of such reservations must be clearly communicated
        before payment. Non-refundable conditions shall not override a guest's statutory rights or
        entitlement to a remedy where Ebaar Homes fails to provide the agreed accommodation.
      </p>
    ),
  },
  {
    heading: "4. Booking Modifications",
    body: (
      <p className="m-0">
        Guests may request changes to check-in dates, check-out dates, apartment type, duration of
        stay and number of registered occupants. Booking modifications are subject to availability
        and applicable pricing. Where the revised booking costs more than the original reservation,
        the guest shall pay the difference. Where the revised booking costs less, any refund shall
        be assessed under the applicable cancellation conditions. Booking modifications must not be
        used to circumvent cancellation charges.
      </p>
    ),
  },
  {
    heading: "5. Early Check-out",
    body: (
      <>
        <p className="m-0">
          Guests who voluntarily depart before their scheduled check-out date shall not ordinarily
          be entitled to a refund for unused accommodation nights. Exceptions may be considered
          where:
        </p>
        <ul>
          <li>A significant accommodation defect remains unresolved.</li>
          <li>The property becomes unsafe or uninhabitable.</li>
          <li>Ebaar Homes fails to provide essential agreed services.</li>
          <li>Exceptional circumstances warrant management approval.</li>
          <li>A refund is required by applicable law.</li>
        </ul>
      </>
    ),
  },
  {
    heading: "6. No-Show Reservations",
    body: (
      <p className="m-0">
        A guest who fails to arrive on the scheduled check-in date without notifying Ebaar Homes may
        be classified as a no-show. Ebaar Homes may release the reserved apartment following
        reasonable attempts to contact the guest. Accommodation payments may be forfeited in
        accordance with the applicable booking conditions and law.
      </p>
    ),
  },
  {
    heading: "7. Cancellation by Ebaar Homes",
    body: (
      <>
        <p className="m-0">
          Where Ebaar Homes cancels a confirmed reservation due to circumstances attributable to the
          Company, the guest shall be offered:
        </p>
        <ul>
          <li>A full refund of payments for services not provided; or</li>
          <li>Suitable alternative accommodation, subject to the guest's acceptance; or</li>
          <li>A rescheduled reservation at a mutually agreed date.</li>
        </ul>
        <p className="m-0">
          Guests shall not be required to accept accommodation credits instead of a refund where
          they are entitled to a monetary refund.
        </p>
      </>
    ),
  },
  {
    heading: "8. Accommodation Defects and Service Failures",
    body: (
      <>
        <p className="m-0">
          Guests must report significant accommodation defects or service failures to management as
          soon as reasonably possible. Examples include unsafe accommodation conditions, serious
          sanitation problems, prolonged water or electricity interruptions, unavailability of
          essential facilities, significant differences between the advertised and actual
          accommodation, and major appliance failures affecting the usability of the apartment.
        </p>
        <p className="m-0">
          Ebaar Homes shall be given a reasonable opportunity to investigate and resolve the issue.
          Depending on the severity and duration of the problem, the Company may provide repairs or
          corrective services, alternative accommodation, a proportionate partial refund, or a full
          refund for affected accommodation where appropriate. Minor inconveniences or temporary
          interruptions that do not materially affect the accommodation may not qualify for a
          refund.
        </p>
      </>
    ),
  },
  {
    heading: "9. Force Majeure and Exceptional Circumstances",
    body: (
      <p className="m-0">
        Where a reservation is affected by circumstances beyond the reasonable control of either
        party, including natural disasters, government restrictions or serious emergencies, Ebaar
        Homes shall assess the circumstances individually. Available remedies may include
        rescheduling the reservation, providing accommodation credit, issuing a partial refund, or
        issuing a full refund where appropriate or legally required.
      </p>
    ),
  },
  {
    heading: "10. Security Deposits",
    body: (
      <p className="m-0">
        Ebaar Homes does not collect a security deposit. Any damage, missing item or outstanding
        charge is handled separately under the Terms and Conditions and applicable law; it is not
        deducted from a deposit.
      </p>
    ),
  },
  {
    heading: "11. Duplicate Payments and Overpayments",
    body: (
      <p className="m-0">
        Where a guest has made a duplicate payment or paid more than the amount due, Ebaar Homes
        shall refund the verified excess amount. The guest may be required to provide transaction
        references or other reasonable evidence of payment.
      </p>
    ),
  },
  {
    heading: "12. Refund Processing",
    body: (
      <p className="m-0">
        Approved accommodation refunds shall be initiated within five to ten business days. Refunds
        shall ordinarily be processed through the original payment method, including bank transfer,
        mobile money, debit or credit card, or authorized third-party payment platforms. Additional
        settlement time may be required by banks and payment service providers. Ebaar Homes shall
        not request a guest's payment PIN, password or card security code to process a refund.
      </p>
    ),
  },
  {
    heading: "13. Third-Party Reservations",
    body: (
      <p className="m-0">
        Reservations made through Airbnb, Booking.com, travel agents or other authorized third-party
        platforms may be governed by the cancellation and refund conditions disclosed through those
        platforms. Refund requests may need to be submitted directly through the relevant booking
        platform. Where mandatory platform requirements conflict with this Policy, the applicable
        platform booking conditions and legal obligations shall prevail.
      </p>
    ),
  },
  {
    heading: "14. Termination Due to Guest Misconduct",
    body: (
      <p className="m-0">
        Where accommodation is lawfully terminated due to serious guest misconduct, fraud,
        unauthorized gatherings, property damage or other material violations of the Terms and
        Conditions, Ebaar Homes may retain amounts reasonably due under the accommodation agreement.
        Any remaining refundable amounts shall be assessed in accordance with applicable law.
      </p>
    ),
  },
  {
    heading: "15. Refund Request Procedure",
    body: (
      <>
        <p className="m-0">Guests requesting a refund should provide:</p>
        <ul>
          <li>Full name.</li>
          <li>Booking reference.</li>
          <li>Reservation dates.</li>
          <li>Payment transaction reference.</li>
          <li>Reason for requesting a refund.</li>
          <li>Supporting documentation, where applicable.</li>
        </ul>
        <p className="m-0">
          Refund requests shall be submitted through the official Ebaar Homes communication
          channels.
        </p>
      </>
    ),
  },
  {
    heading: "16. Refund Disputes",
    body: (
      <p className="m-0">
        Guests who disagree with a refund decision may request a management review. Ebaar Homes
        shall investigate the complaint and communicate its decision within a reasonable period.
        Nothing in this Policy prevents a guest from exercising their rights under applicable law.
      </p>
    ),
  },
  {
    heading: "17. Contact Information",
    body: (
      <>
        <p className="m-0">Reservations and Customer Support, Ebaar Homes</p>
        <ContactDetails />
        <p className="m-0">
          Send your request through the{" "}
          <Link href="/contact" className={LINK}>
            contact page
          </Link>
          .
        </p>
      </>
    ),
  },
  {
    heading: "18. Governing Law",
    body: (
      <p className="m-0">This Policy shall be governed by the laws of the Republic of Ghana.</p>
    ),
  },
];

export default function RefundPolicyPage() {
  return (
    <>
      <LegalPage
        label="Refund policy"
        title="Refund and Cancellation Policy"
        updated="December 2026"
        sections={SECTIONS}
      />
    </>
  );
}
