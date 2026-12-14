import type { Metadata } from "next";
import Link from "next/link";
import { notFound, redirect } from "next/navigation";

import { ButtonLink, Card, DisplayHeading, MonoLabel } from "@superhost/ui";
import type { PaymentReceived } from "@superhost/validation";

import { ApiError, guestApi } from "../../../../../lib/api";
import { ruleOf } from "../../../../../lib/api";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Payment — Ebaar Homes",
  robots: { index: false, follow: false },
};

function failureCopy(error: ApiError): string {
  if (error.status === 503) {
    return "Online payment is not available right now. Contact us and we will help.";
  }
  if (ruleOf(error) === "payment_pending") {
    return "Paystack has not finished this payment yet. Check the booking again in a moment.";
  }
  if (ruleOf(error) === "payment_failed") {
    return "Paystack did not accept that payment. You can try again from the booking page.";
  }
  if (ruleOf(error) === "payment_mismatch") {
    return "That payment does not match this booking. Contact us before trying again.";
  }
  return "We could not confirm this payment. Check the booking again in a moment, or contact us.";
}

export default async function PaymentReturnPage({
  params,
  searchParams,
}: {
  params: Promise<{ ref: string }>;
  searchParams: Promise<{ reference?: string | string[]; trxref?: string | string[] }>;
}) {
  const { ref } = await params;
  const query = await searchParams;
  const raw = query.reference ?? query.trxref;
  const reference = Array.isArray(raw) ? raw[0] : raw;

  if (!reference) {
    return (
      <div className="mx-auto w-full max-w-[720px] px-4 py-16 md:px-6">
        <Card className="flex flex-col items-start gap-4">
          <MonoLabel>Payment</MonoLabel>
          <DisplayHeading as="h1" size="md">
            No payment reference.
          </DisplayHeading>
          <p className="m-0 font-sans text-body text-slate">
            Paystack did not send a reference back. Open the booking and try again.
          </p>
          <ButtonLink as={Link} href={`/bookings/${ref}`}>
            Back to the booking
          </ButtonLink>
        </Card>
      </div>
    );
  }

  let failure: string | null = null;
  try {
    await guestApi<PaymentReceived>(`/v1/guest/bookings/${encodeURIComponent(ref)}/pay/verify`, {
      method: "POST",
      body: { reference },
    });
  } catch (error) {
    if (error instanceof ApiError) {
      if (error.status === 404) notFound();
      failure = failureCopy(error);
    } else {
      throw error;
    }
  }

  if (!failure) redirect(`/bookings/${encodeURIComponent(ref)}?paid=1`);

  return (
    <div className="mx-auto w-full max-w-[720px] px-4 py-16 md:px-6">
      <Card className="flex flex-col items-start gap-4">
        <MonoLabel>Payment</MonoLabel>
        <DisplayHeading as="h1" size="md">
          Not confirmed yet.
        </DisplayHeading>
        <p className="m-0 font-sans text-body text-slate">{failure}</p>
        <div className="flex flex-wrap gap-3">
          <ButtonLink as={Link} href={`/bookings/${encodeURIComponent(ref)}`}>
            Back to the booking
          </ButtonLink>
          <ButtonLink
            as={Link}
            href={`/bookings/${encodeURIComponent(ref)}/payment?reference=${encodeURIComponent(reference)}`}
            variant="ghost"
          >
            Check again
          </ButtonLink>
        </div>
      </Card>
    </div>
  );
}
