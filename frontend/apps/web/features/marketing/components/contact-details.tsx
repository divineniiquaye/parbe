import { contactEmail, contactPhone, contactPhoneHref } from "../../../lib/env";

export function ContactDetails() {
  if (!contactEmail && !contactPhone) {
    return <p className="m-0">Use the contact details on the homepage and we will answer.</p>;
  }

  return (
    <p className="m-0">
      Write to us
      {contactEmail ? (
        <>
          {" "}
          at <a href={`mailto:${contactEmail}`}>{contactEmail}</a>
        </>
      ) : null}
      {contactPhone && contactPhoneHref ? (
        <>
          {contactEmail ? " or call" : " Call"} <a href={contactPhoneHref}>{contactPhone}</a>
        </>
      ) : null}
      . We answer every day between 08:00 and 20:00.
    </p>
  );
}
