import type { Metadata } from "next";
import Link from "next/link";

import {
  ContactDetails,
  LegalPage,
  type LegalSection,
  pageMetadata,
} from "../../../features/marketing";

export const metadata: Metadata = pageMetadata({
  path: "/privacy",
  title: "Privacy — Ebaar Homes",
  description:
    "How Ebaar Homes collects, uses, stores, shares and protects personal information under the Data Protection Act, 2012 (Act 843) of Ghana.",
});

// Constants at module scope: react-perf (jsx-no-new-array-as-prop) flags fresh literals per render.
const LINK = "font-medium text-clay underline underline-offset-4";
const SUBHEADING = "m-0 font-sans text-body font-medium text-ink";

// The owner's text (Privacy and Data Protection Policy), copied verbatim. Lists are lists;
// sub-headings are h3. Placeholders are replaced by the site's contact component.
const SECTIONS: LegalSection[] = [
  {
    heading: "1. Introduction",
    body: (
      <>
        <p className="m-0">
          Ebaar Homes is committed to protecting the privacy, confidentiality and security of
          personal information collected from guests, prospective guests, visitors and individuals
          who interact with its accommodation services. This Privacy Policy explains how Ebaar Homes
          collects, uses, stores, shares and protects personal information in accordance with the
          Data Protection Act, 2012 (Act 843) of the Republic of Ghana and other applicable
          legislation.
        </p>
      </>
    ),
  },
  {
    heading: "2. Scope",
    body: (
      <p className="m-0">
        This Privacy Policy applies to information collected through the Ebaar Homes website and
        digital platforms, online and offline accommodation reservations, third-party booking
        platforms, guest registration and check-in processes, telephone, email, WhatsApp and social
        media communications, CCTV and property security systems, and guest feedback and customer
        support services.
      </p>
    ),
  },
  {
    heading: "3. Information We Collect",
    body: (
      <>
        <h3 className={SUBHEADING}>3.1 Personal Identification Information</h3>
        <p className="m-0">
          Full name, date of birth where necessary, nationality where required, telephone number,
          email address, residential address where necessary, and government-issued identification
          details.
        </p>
        <h3 className={SUBHEADING}>3.2 Reservation Information</h3>
        <p className="m-0">
          Check-in and check-out dates, apartment preferences, number of occupants, booking history,
          special accommodation requests and visitor registration information.
        </p>
        <h3 className={SUBHEADING}>3.3 Financial Information</h3>
        <p className="m-0">
          Payment transaction references, billing information, payment method, refund account
          details. Where payments are processed by third-party payment providers, their respective
          privacy and security policies may also apply. Ebaar Homes shall not unnecessarily retain
          full payment card numbers, card security codes or mobile money PINs.
        </p>
        <h3 className={SUBHEADING}>3.4 Technical Information</h3>
        <p className="m-0">
          The website uses only the essential cookies needed to keep you signed in, to protect your
          session and, when you open the chat, to keep your chat conversation. It does not use
          analytics, advertising or marketing cookies, and it does not load third-party trackers.
        </p>
        <h3 className={SUBHEADING}>3.5 Security Information</h3>
        <p className="m-0">
          Ebaar Homes may collect CCTV footage from designated common areas, property access
          records, visitor registration records and security incident reports.
        </p>
        <h3 className={SUBHEADING}>3.6 Special Personal Information</h3>
        <p className="m-0">
          Health, disability or accessibility information shall only be collected where necessary to
          accommodate a guest's request, respond to an emergency or satisfy another lawful purpose.
          Such information shall receive appropriate additional protection.
        </p>
        <h3 className={SUBHEADING}>3.7 Website Visits</h3>
        <p className="m-0">
          We count visits to this website without cookies. When you open a page, your browser sends
          one small message to our own website server containing the page path and the address of
          the page that referred you; we keep only the referring domain. To count unique visitors,
          our server computes a salted hash from your IP address and browser user-agent string. The
          daily salt is deleted after two days, so visits cannot be linked across days, and the IP
          address and the user-agent string are never stored. Each visit record keeps only the page
          path, the referring domain, a two-letter country code and a device class (mobile, tablet
          or desktop), and is kept for 13 months. We honour Global Privacy Control and Do Not Track:
          when either is enabled, no visit is recorded.
        </p>
        <h3 className={SUBHEADING}>3.8 Website Chat</h3>
        <p className="m-0">
          If you open the chat, we set one essential cookie in your browser so that your
          conversation survives page changes. The cookie lasts 30 days, identifies only that
          browser's chat and is not used for analytics or advertising. We keep chat messages and any
          name, email address or phone number you give us in the chat for up to 24 months after the
          last message, and then delete them. To limit the number of new conversations from one
          connection, our web server computes a salted hash of your IP address; the address is never
          sent on to our booking system and never stored, and the hash is cleared after two days.
        </p>
        <h3 className={SUBHEADING}>3.9 Reviews and Review Requests</h3>
        <p className="m-0">
          After a stay we may invite you to review it by email or text message. The invitation
          contains a single-use link, and we record that the invitation was sent and whether the
          link was used. A review you submit shows the display name you choose, the month of your
          stay, your ratings and your comment on the property page. Your email address, phone number
          and booking reference are never published with a review.
        </p>
        <h3 className={SUBHEADING}>3.10 Restriction Records</h3>
        <p className="m-0">
          Where we have suspended or banned a person from making further bookings, we keep a record
          of the restriction, the reason for it and its dates. The record remains while the
          restriction is active and for 24 months after it is lifted, and is then deleted. A
          restriction is never shown on the website.
        </p>
        <h3 className={SUBHEADING}>3.11 Sign-in Sessions</h3>
        <p className="m-0">
          Each time you sign in, we keep the IP address the sign-in came from and the device it was
          made on, shown as a browser and system such as “Chrome on Windows” or “Safari on iPhone”.
          You can see these for your own sessions in your account; staff see the same list for their
          own sessions in the admin settings. No one else can see them, and there is no team-wide
          view of sign-in addresses. You can sign out one session, or every session at once. Sign-in
          records are not written to our logs. We delete a session 30 days after it expires.
          Deletion runs when someone signs in, not on a timer, so an old session can stay a little
          longer. This is separate from website visit counting and chat, which never store your IP
          address (sections 3.7 and 3.8).
        </p>
        <h3 className={SUBHEADING}>3.12 Trusted Browsers and Sign-in Codes</h3>
        <p className="m-0">
          If you turn on “Ask for a code on new devices” in your account, a password sign-in from a
          browser you have not trusted asks for a six-digit code. We send the code to your verified
          email address. If your email address is not usable, we send it by text message to your
          verified Ghana mobile number. If neither is usable, the sign-in stops and no code is sent.
          The code expires after five minutes and stops working after three wrong entries. A browser
          you confirm stays trusted for 30 days, and the code is not asked for again from that
          browser during that time.
        </p>
        <p className="m-0">
          For each trusted browser we keep a record: a short label such as “Chrome on Windows”, the
          time you confirmed it, the time it was last used and the time its trust ends. The record
          holds no IP address. The browser holds its trust in a sign-in cookie that carries a random
          token, and we keep only a hash of that token. Signing out of all sessions also removes
          your trusted browsers. An expired trusted browser is removed from the record the next time
          you confirm a browser.
        </p>
        <h3 className={SUBHEADING}>3.13 Supplier and Expense Records</h3>
        <p className="m-0">
          When we pay a supplier for a bill or a repair at one of our properties, a member of staff
          records the payment on the maintenance and bills page. Each record holds the property; the
          category and its group (bill, repair, supply or other); the date paid; the amount and
          currency; the payee’s name and whether the payee is a vendor or a person; for a bill, the
          billing period it covers; an optional description; an optional invoice or receipt number;
          the maintenance ticket it relates to, if there is one; and the member of staff who entered
          it. We do not store receipt or invoice files, only the number that is typed in. A payee
          who is a person, such as an individual tradesperson, is named in the record, so the record
          can hold personal information. We keep these records as financial records for a target of
          six years after the date paid. A record is removed only when a member of staff deletes it.
          No automatic deletion has been set up yet.
        </p>
      </>
    ),
  },
  {
    heading: "4. Purpose of Information Collection",
    body: (
      <>
        <p className="m-0">Personal information may be processed for the following purposes:</p>
        <ul>
          <li>Managing accommodation reservations and verifying guest identities.</li>
          <li>Processing payments and refunds and providing accommodation and related services.</li>
          <li>
            Managing property access and security and preventing fraud and unauthorized activities.
          </li>
          <li>Responding to guest inquiries and complaints.</li>
          <li>Managing property damage and insurance claims.</li>
          <li>Improving accommodation services.</li>
          <li>Complying with legal and regulatory obligations.</li>
          <li>Sending promotional communications where lawfully permitted.</li>
        </ul>
      </>
    ),
  },
  {
    heading: "5. Lawful Processing",
    body: (
      <p className="m-0">
        Ebaar Homes shall process personal information only where a lawful basis exists, including
        performance of an accommodation agreement, compliance with legal obligations, protection of
        legitimate interests subject to the rights of individuals, protection of an individual's
        vital interests, and consent where required by law. Personal information shall be relevant,
        adequate and limited to what is reasonably necessary.
      </p>
    ),
  },
  {
    heading: "6. CCTV and Property Surveillance",
    body: (
      <p className="m-0">
        CCTV systems may be installed in designated areas to protect guests, employees and property.
        These areas may include property entrances and exits, reception areas, parking areas, common
        corridors and external property surroundings. CCTV surveillance shall not be conducted
        inside guest apartments, bedrooms, bathrooms, changing rooms or other areas where guests
        reasonably expect privacy. Appropriate signage shall be displayed in monitored areas. Access
        to CCTV footage shall be restricted to authorized personnel.
      </p>
    ),
  },
  {
    heading: "7. Internet and Wi-Fi Privacy",
    body: (
      <p className="m-0">
        Where complimentary Wi-Fi is provided, limited technical information may be processed for
        network administration, troubleshooting, security and lawful investigations. Ebaar Homes
        shall not routinely monitor the contents of guests' private communications. Guests are
        encouraged to use secure websites and appropriate device security measures when accessing
        shared internet services.
      </p>
    ),
  },
  {
    heading: "8. Information Sharing and Disclosure",
    body: (
      <>
        <p className="m-0">
          Ebaar Homes may share personal information, where necessary and lawful, with payment
          processing companies, online accommodation booking platforms, property management software
          providers, authorized security service providers, information technology service
          providers, insurance companies, professional advisers, and regulatory authorities and law
          enforcement agencies where legally required or permitted. Ebaar Homes shall not sell or
          rent guests' personal information to third parties. Service providers handling personal
          information on behalf of Ebaar Homes shall be subject to appropriate confidentiality and
          data protection requirements.
        </p>
        <h3 className={SUBHEADING}>8.1 Messages we send</h3>
        <p className="m-0">
          We send booking messages by email, text message and, if you turn them on, browser
          notifications. Depending on our settings, these go through Plunk (email), AppStract (text
          messages in Ghana) or OneSignal, Inc. (email, text and RCS messages outside Ghana, and
          browser notifications). The provider receives your email address or phone number, the
          message itself and, for browser notifications, an identifier for your browser. We do not
          give them your name as a separate field, your bookings or your payment details. Text and
          RCS messages tell us whether they were delivered; we keep that status with the message
          record. You can choose which messages you get in your account under Notifications, turn
          browser notifications off at any time, and reply STOP to a text from OneSignal to stop
          texts from that sender.
        </p>
        <p className="m-0">
          Payments are taken by Paystack, a payment processor. It is not one of the messaging
          providers named above.
        </p>
        <p className="m-0">
          In-app notifications appear in your account and in the notification bell on the site. They
          are stored in our own database and are not sent to any provider.
        </p>
      </>
    ),
  },
  {
    heading: "9. International Data Transfers",
    body: (
      <>
        <p className="m-0">
          Where third-party booking platforms, cloud service providers or other technology partners
          process information outside Ghana, Ebaar Homes shall take appropriate steps to ensure that
          personal information receives protection consistent with applicable data protection
          legislation.
        </p>
        <p className="m-0">
          Messages sent through OneSignal, Inc. (United States) are an international transfer. When
          OneSignal sends an email, a text message or a browser notification for us, your email
          address or phone number, the message text and, for browser notifications, an identifier
          for your browser go to OneSignal, Inc. Which provider sends a message depends on our
          settings (section 8.1).
        </p>
      </>
    ),
  },
  {
    heading: "10. Data Retention",
    body: (
      <>
        <p className="m-0">
          Personal information shall not be retained for longer than reasonably necessary. Subject
          to applicable legal requirements, Ebaar Homes may apply the following retention periods:
        </p>
        <ul>
          <li>Booking and financial records: up to six years or longer where legally required.</li>
          <li>
            Guest identification records: up to 12 months unless longer retention is necessary or
            legally required.
          </li>
          <li>
            CCTV recordings: up to 30 days, except where required for an investigation, legal
            proceeding or security incident.
          </li>
          <li>Visitor records: up to 90 days, unless required for a legitimate investigation.</li>
          <li>
            Marketing information: until consent is withdrawn or the information is no longer
            necessary.
          </li>
          <li>
            Website visit records: up to 13 months. The daily salt used to count unique visitors is
            deleted after two days.
          </li>
          <li>
            Chat messages and contact details provided in the chat: up to 24 months after the last
            message.
          </li>
          <li>
            Restriction records: while the restriction is active and for 24 months after it is
            lifted.
          </li>
          <li>
            Sign-in session records: 30 days after each session expires, removed during sign-ins
            rather than on a timer.
          </li>
          <li>
            Trusted browser records: trust lasts 30 days, and an expired record is removed the next
            time you confirm a browser.
          </li>
          <li>
            Supplier and expense records: a target of six years after the date paid, removed only
            when a member of staff deletes them.
          </li>
          <li>
            In-app notifications: removed 90 days after they are read, or 365 days after they are
            created, whichever comes first.
          </li>
          <li>
            Browser push subscriptions: removed 30 days after you turn them off, or after OneSignal
            reports that the browser is no longer subscribed.
          </li>
          <li>
            Delivery reports from AppStract and OneSignal: removed 30 days after they are received.
          </li>
          <li>Message delivery records: no automatic deletion has been set up yet.</li>
        </ul>
        <p className="m-0">
          Information subject to an ongoing dispute, investigation or legal obligation may be
          retained until the relevant matter is resolved. Personal information shall subsequently be
          securely deleted, destroyed or anonymized.
        </p>
      </>
    ),
  },
  {
    heading: "11. Data Security",
    body: (
      <p className="m-0">
        Ebaar Homes shall implement reasonable administrative, physical and technical safeguards to
        protect personal information. These may include restricted access to guest records, password
        protection and access controls, encryption where appropriate, secure storage of physical
        records, employee confidentiality obligations, secure payment processing, regular security
        reviews, and appropriate data backup and recovery procedures.
      </p>
    ),
  },
  {
    heading: "12. Guest Data Protection Rights",
    body: (
      <p className="m-0">
        Subject to applicable law, individuals may have the right to request access to their
        personal information, request correction of inaccurate information, request deletion of
        information where legally permitted, object to certain processing activities, withdraw
        consent where processing relies on consent, object to direct marketing, and submit a
        complaint to the Data Protection Commission of Ghana. Ebaar Homes may verify the identity of
        an individual before responding to a data protection request.
      </p>
    ),
  },
  {
    heading: "13. Cookies",
    body: (
      <p className="m-0">
        The Ebaar Homes website uses only the essential cookies required to sign you in, keep your
        session secure and, when you open the chat, keep your chat conversation. It does not use
        analytics, advertising or marketing cookies and does not load third-party trackers. You can
        clear or block cookies in your browser, but signing in will not work without the essential
        ones. A sign-in from a browser you have not trusted sets a short-lived cookie for the code
        step, for up to 15 minutes. A browser you confirm keeps a sign-in cookie for 30 days
        (section 3.12).
      </p>
    ),
  },
  {
    heading: "14. Marketing Communications",
    body: (
      <>
        <p className="m-0">
          Ebaar Homes may send promotional offers, accommodation updates and marketing
          communications where permitted by law. Guests may unsubscribe or withdraw their marketing
          consent at any time. Withdrawal of marketing consent shall not affect essential
          communications relating to existing reservations.
        </p>
        <p className="m-0">
          Booking emails and text messages about a stay you have booked are service messages, not
          marketing. You cannot turn off booking emails. You can choose whether to get booking text
          messages in your account under Notifications.
        </p>
      </>
    ),
  },
  {
    heading: "15. Children's Privacy",
    body: (
      <p className="m-0">
        Accommodation reservations must be made by adults. Information relating to children shall
        only be collected where reasonably necessary for accommodation, safety or legal purposes,
        with appropriate parental or guardian authorization where required.
      </p>
    ),
  },
  {
    heading: "16. Personal Data Breaches",
    body: (
      <p className="m-0">
        Where a personal data breach occurs, Ebaar Homes shall take appropriate steps to contain and
        investigate the incident, assess the nature and potential impact of the breach, implement
        corrective measures, notify the Data Protection Commission and affected individuals where
        required by law, and prevent similar incidents from recurring.
      </p>
    ),
  },
  {
    heading: "17. Third-Party Booking Platforms",
    body: (
      <p className="m-0">
        Guests who make reservations through third-party platforms may also be subject to the
        privacy policies of those platforms. Ebaar Homes remains responsible for personal
        information processed under its own control.
      </p>
    ),
  },
  {
    heading: "18. Changes to this Privacy Policy",
    body: (
      <p className="m-0">
        This Privacy Policy may be updated periodically to reflect changes in business operations,
        technology or applicable legislation. The updated version shall be made available through
        appropriate communication channels.
      </p>
    ),
  },
  {
    heading: "19. Contact Information",
    body: (
      <>
        <p className="m-0">
          For privacy inquiries, complaints or data protection requests, please contact:
        </p>
        <p className="m-0">Data Protection Supervisor, Ebaar Homes</p>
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
    heading: "20. Regulatory Complaints",
    body: (
      <>
        <p className="m-0">
          Individuals may also submit data protection complaints to the Data Protection Commission
          of Ghana.
        </p>
        <p className="m-0">Website: www.dataprotection.org.gh</p>
      </>
    ),
  },
];

export default function PrivacyPage() {
  return (
    <>
      <LegalPage
        label="Privacy"
        title="Privacy and Data Protection Policy"
        updated="December 2026"
        sections={SECTIONS}
      />
    </>
  );
}
