import type { Metadata } from "next";
import Link from "next/link";

import {
  ContactDetails,
  LegalPage,
  type LegalSection,
  pageMetadata,
} from "../../../features/marketing";

export const metadata: Metadata = pageMetadata({
  path: "/terms",
  title: "Terms — Ebaar Homes",
  description:
    "The terms of a short stay with Ebaar Homes in Accra: reservations, payments, check-in, house rules, refunds and liability.",
});

// Constants at module scope: react-perf (jsx-no-new-array-as-prop) flags fresh literals per render.
const LINK = "font-medium text-clay underline underline-offset-4";
const SUBHEADING = "m-0 font-sans text-body font-medium text-ink";

// The owner's text (Short-Stay Accommodation Terms and Conditions), copied verbatim. Lists are
// lists; sub-headings are h3. Placeholders are replaced by the site's contact component or dropped.
const SECTIONS: LegalSection[] = [
  {
    heading: "1. Introduction",
    body: (
      <p className="m-0">
        These Terms and Conditions govern the reservation, occupation and use of short-stay
        accommodation, facilities and services managed by Ebaar Homes (the “Company”). By making a
        reservation, checking into the property or accepting these Terms and Conditions, the guest
        agrees to comply with the provisions contained herein.
      </p>
    ),
  },
  {
    heading: "2. Eligibility and Guest Registration",
    body: (
      <ul>
        <li>Guests making reservations must be at least 18 years old.</li>
        <li>Guests must provide valid government-issued identification upon request.</li>
        <li>All overnight occupants must be registered with Ebaar Homes.</li>
        <li>Minors must be accompanied and supervised by a responsible adult.</li>
        <li>Guests must provide accurate personal and booking information.</li>
        <li>
          Ebaar Homes reserves the right to refuse accommodation where identification requirements
          are not satisfied or fraudulent activity is reasonably suspected.
        </li>
      </ul>
    ),
  },
  {
    heading: "3. Reservations and Payments",
    body: (
      <ul>
        <li>Reservations are subject to availability and payment confirmation.</li>
        <li>Full payment must be made before check-in unless otherwise agreed in writing.</li>
        <li>
          All applicable accommodation charges, taxes and additional service fees shall be
          communicated before booking confirmation.
        </li>
        <li>Reservations may not be transferred to another person without prior approval.</li>
        <li>Extensions of stay are subject to availability and additional payment.</li>
      </ul>
    ),
  },
  {
    heading: "4. Check-in and Check-out",
    body: (
      <ul>
        <li>Standard check-in time: 2:00 PM.</li>
        <li>Standard check-out time: 11:00 AM.</li>
        <li>
          Early check-in and late check-out are subject to availability and may attract additional
          charges.
        </li>
        <li>
          Unauthorized late check-out may result in additional accommodation charges, provided such
          charges are reasonable and disclosed.
        </li>
        <li>
          Guests must return all keys, access cards and other property access devices upon
          departure.
        </li>
      </ul>
    ),
  },
  {
    heading: "5. Security Deposit",
    body: (
      <p className="m-0">
        Ebaar Homes does not require or collect a security deposit. Damage to furniture, appliances,
        fittings or other property, missing items, lost keys or access cards, and excessive cleaning
        may be charged separately where the guest is responsible, with reasonable supporting
        evidence and subject to applicable law.
      </p>
    ),
  },
  {
    heading: "6. Occupancy and Visitors",
    body: (
      <p className="m-0">
        Guests must not exceed the maximum occupancy assigned to their apartment. Visitors must
        comply with the property's security and registration requirements. Overnight visitors
        require prior approval from management. The registered guest shall be responsible for the
        conduct of their visitors and accompanying occupants. Unauthorized parties, commercial
        gatherings, events and large social gatherings are prohibited.
      </p>
    ),
  },
  {
    heading: "7. Use of Property and Facilities",
    body: (
      <>
        <p className="m-0">
          Guests shall use all facilities responsibly and exclusively for their intended purposes.
        </p>
        <h3 className={SUBHEADING}>7.1 Gym Facilities</h3>
        <ul>
          <li>Guests must follow all displayed gym rules and operating instructions.</li>
          <li>Guests must wear appropriate exercise clothing and footwear.</li>
          <li>Equipment must be returned to its designated position after use.</li>
          <li>Children under 16 are not permitted to use the gym.</li>
          <li>
            Guests with medical conditions should obtain appropriate medical advice before
            exercising.
          </li>
          <li>Damaged or malfunctioning equipment must be reported immediately.</li>
        </ul>
        <p className="m-0">
          Guests acknowledge the inherent risks associated with physical exercise. Nothing in this
          provision excludes liability arising from negligence or other legal obligations of Ebaar
          Homes.
        </p>
        <h3 className={SUBHEADING}>7.2 Internet and Wi-Fi</h3>
        <p className="m-0">
          Complimentary internet access may be provided during the guest's stay. Guests shall not
          use the internet connection for fraudulent or unlawful activities, unauthorized access to
          computer systems, distribution of malicious software, harassment or unlawful distribution
          of copyrighted material.
        </p>
        <p className="m-0">
          Internet speed and availability may be affected by external service providers. Ebaar Homes
          shall take reasonable steps to resolve reported connectivity issues.
        </p>
        <h3 className={SUBHEADING}>7.3 Kitchen and Appliances</h3>
        <p className="m-0">
          Guests must operate kitchen appliances according to provided instructions, avoid leaving
          cooking appliances unattended, switch off appliances after use, maintain reasonable
          kitchen cleanliness and report electrical, gas or appliance faults immediately. Guests
          shall not undertake unauthorized repairs or modifications.
        </p>
        <h3 className={SUBHEADING}>7.4 Balconies</h3>
        <p className="m-0">
          Guests must not climb, sit or stand on balcony railings, throw objects from balconies,
          engage in activities that endanger themselves or others, leave children unattended on
          balconies or use open flames or unauthorized cooking equipment on balconies.
        </p>
        <h3 className={SUBHEADING}>7.5 Fire Safety Equipment</h3>
        <p className="m-0">
          Fire extinguishers, smoke detectors where installed, emergency exits and other safety
          equipment must not be obstructed, removed, disabled or tampered with. Fire extinguishers
          must only be used for legitimate emergency purposes. Guests must familiarize themselves
          with emergency evacuation instructions provided at the property.
        </p>
      </>
    ),
  },
  {
    heading: "8. Smoking and Prohibited Substances",
    body: (
      <p className="m-0">
        Smoking, vaping and the use of shisha are prohibited inside apartments and enclosed common
        areas. Smoking is permitted only in designated areas, where available. The possession or use
        of illegal substances and other unlawful activities are strictly prohibited. Guests may be
        charged reasonable cleaning, deodorization or restoration costs resulting from violations.
      </p>
    ),
  },
  {
    heading: "9. Noise and Guest Conduct",
    body: (
      <p className="m-0">
        Quiet hours shall be observed between 10:00 PM and 7:00 AM. Guests must respect the privacy,
        comfort and safety of other occupants, employees and neighboring properties. Harassment,
        violence, excessive noise, threatening behavior and unlawful activities are prohibited.
      </p>
    ),
  },
  {
    heading: "10. Housekeeping and Cleanliness",
    body: (
      <p className="m-0">
        Guests must maintain their apartments in a reasonably clean and hygienic condition.
        Housekeeping services shall be provided according to the applicable booking arrangement.
        Additional housekeeping, laundry and cleaning services may attract additional charges.
        Guests must dispose of waste in designated areas.
      </p>
    ),
  },
  {
    heading: "11. Pets",
    body: (
      <p className="m-0">
        Pets are not permitted unless expressly approved by Ebaar Homes before arrival, subject to
        applicable legal requirements. Approved pets may be subject to additional conditions and
        cleaning charges.
      </p>
    ),
  },
  {
    heading: "12. Property Damage and Missing Items",
    body: (
      <p className="m-0">
        Guests shall be responsible for damage or loss caused by their negligence, misuse or
        deliberate actions, including those of their visitors. Existing damage should be reported
        promptly after check-in. Ebaar Homes reserves the right to recover reasonable repair or
        replacement costs, excluding ordinary wear and tear.
      </p>
    ),
  },
  {
    heading: "13. Security and Access",
    body: (
      <p className="m-0">
        Guests must keep apartment doors and windows appropriately secured. Keys, access cards,
        passwords and entry codes must not be shared with unauthorized persons. Where CCTV is
        installed, surveillance shall be limited to appropriate common areas, entrances, parking
        areas and external spaces for legitimate security purposes. CCTV cameras shall not be
        installed inside guest apartments, bathrooms or other private accommodation spaces.
      </p>
    ),
  },
  {
    heading: "14. Management Right of Entry",
    body: (
      <p className="m-0">
        Ebaar Homes may access an occupied apartment for emergency situations, essential repairs and
        maintenance, agreed housekeeping services, legitimate safety or security concerns, or
        compliance with lawful regulatory requirements. Except in emergencies or where otherwise
        legally justified, reasonable prior notice shall be provided.
      </p>
    ),
  },
  {
    heading: "15. Personal Belongings",
    body: (
      <p className="m-0">
        Guests are responsible for securing their personal belongings. Ebaar Homes shall not be
        responsible for loss, theft or damage to personal belongings except where liability arises
        from its negligence, misconduct or applicable law. Found items shall be handled in
        accordance with the Company's lost-property procedures.
      </p>
    ),
  },
  {
    heading: "16. Utility and Service Interruptions",
    body: (
      <p className="m-0">
        Electricity, water, internet and other services may occasionally be interrupted due to
        maintenance, external providers or circumstances beyond the Company's reasonable control.
        Ebaar Homes shall take reasonable steps to restore affected services. Where an interruption
        materially affects the habitability or agreed standard of accommodation, appropriate
        remedies shall be considered under the Refund and Cancellation Policy and applicable law.
      </p>
    ),
  },
  {
    heading: "17. Health, Safety and Emergencies",
    body: (
      <p className="m-0">
        Guests must comply with all reasonable health and safety instructions. Accidents, injuries,
        suspected hazards and emergencies must be reported promptly to management. Guests must not
        undertake activities that endanger other occupants, employees or the property.
      </p>
    ),
  },
  {
    heading: "18. Termination of Accommodation",
    body: (
      <p className="m-0">
        Ebaar Homes may terminate a guest's stay on reasonable grounds, including serious or
        repeated violations of these Terms and Conditions, non-payment of accommodation charges,
        fraudulent or unlawful activity, violence, harassment or threatening conduct, unauthorized
        occupancy or gatherings, deliberate property damage, or serious threats to health or safety.
        Termination shall be carried out lawfully. Any refund entitlement shall be assessed under
        the Refund and Cancellation Policy and applicable law.
      </p>
    ),
  },
  {
    heading: "19. Limitation of Liability",
    body: (
      <p className="m-0">
        Ebaar Homes shall not be liable for losses arising solely from circumstances outside its
        reasonable control or the guest's own negligence. Nothing in these Terms and Conditions
        excludes or limits liability where such exclusion or limitation is prohibited by law,
        including liability arising from the Company's negligence where applicable.
      </p>
    ),
  },
  {
    heading: "20. Force Majeure",
    body: (
      <p className="m-0">
        Neither party shall be liable for failure to perform obligations caused by circumstances
        reasonably beyond its control, including natural disasters, government restrictions, major
        utility failures and other emergencies. Any affected booking shall be handled in accordance
        with the Refund and Cancellation Policy and applicable law.
      </p>
    ),
  },
  {
    heading: "21. Privacy and Personal Information",
    body: (
      <>
        <p className="m-0">
          Guest information shall be collected, processed and protected in accordance with the Ebaar
          Homes Privacy Policy and applicable data protection legislation.
        </p>
        <p className="m-0">
          Signing in. Each sign-in session records the IP address and the device for your own
          account, and only you can see them. If you turn on “Ask for a code on new devices” in your
          account, a password sign-in from a browser you have not trusted asks for a six-digit code,
          sent to your verified email address or, if that is not usable, by text message to a
          verified Ghana mobile number. You can sign out any session, or every session, from your
          account. Sections 3.11 and 3.12 of the Privacy and Data Protection Policy describe these
          records.
        </p>
        <p className="m-0">
          Messages. We send booking messages by email and by text message. Text messages go only to
          a verified phone number and may be charged at your mobile operator’s standard SMS rates.
          Browser notifications are sent only if you turn them on in your account, and you can turn
          them off at any time. Section 8.1 of the Privacy and Data Protection Policy describes
          these messages and the providers that send them.
        </p>
      </>
    ),
  },
  {
    heading: "22. Complaints and Dispute Resolution",
    body: (
      <p className="m-0">
        Guests should report complaints to management promptly to allow reasonable investigation and
        resolution. Where a dispute cannot be resolved amicably, either party may pursue mediation
        or other lawful remedies.
      </p>
    ),
  },
  {
    heading: "23. Governing Law",
    body: (
      <p className="m-0">
        These Terms and Conditions shall be governed by the laws of the Republic of Ghana.
      </p>
    ),
  },
  {
    heading: "24. Amendments",
    body: (
      <p className="m-0">
        Ebaar Homes may update these Terms and Conditions periodically. Material changes shall not
        retrospectively alter confirmed booking terms without lawful justification or agreement.
      </p>
    ),
  },
  {
    heading: "25. Contact Information",
    body: (
      <>
        <p className="m-0">Ebaar Homes</p>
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
    heading: "26. Guest Acceptance",
    body: (
      <p className="m-0">
        By confirming a reservation or expressly accepting these Terms and Conditions, the guest
        acknowledges that they have read, understood and agreed to the applicable booking
        conditions.
      </p>
    ),
  },
];

export default function TermsPage() {
  return (
    <>
      <LegalPage
        label="Terms"
        title="Short-Stay Accommodation Terms and Conditions"
        updated="December 2026"
        sections={SECTIONS}
      />
    </>
  );
}
