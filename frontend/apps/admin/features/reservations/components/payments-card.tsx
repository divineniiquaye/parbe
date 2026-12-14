import { formatInstant } from "@/lib/dates";
import { formatMoney } from "@/lib/money";
import {
  Card,
  MonoLabel,
  SectionHeading,
  StatusPill,
  Table,
  TBody,
  TCell,
  THead,
  TRow,
} from "@superhost/ui";
import type { PaymentAttempt, Refund, ReservationPayments } from "@superhost/validation";

/*
 * The read-only Payments card on one stay (design-tokens.md §8.8, api.md §29). It lists what
 * Paystack did and, under the totals, says where a refund is actually made. It has no button, no
 * dialog and no action: refunds are issued in the Paystack dashboard and only recorded here.
 */

const CARD_HEADING = "text-subheading-lg md:text-subheading-lg";
const PAYSTACK_NOTE =
  "Refunds are made in the Paystack dashboard and appear here when Paystack reports them.";

function money(minor: number | null, currency: string | null): string {
  if (minor === null) return "Not paid";
  if (currency === null) return "—";
  return formatMoney(minor, currency);
}

function refundedMoney(minor: number, currency: string | null): string {
  if (currency === null) return String(minor);
  return formatMoney(minor, currency);
}

function AttemptsTable({ attempts, timeZone }: { attempts: PaymentAttempt[]; timeZone: string }) {
  if (attempts.length === 0) {
    return <p className="m-0 font-sans text-body-sm text-slate">No payment attempts yet.</p>;
  }
  return (
    <Table label="Payment attempts">
      <THead>
        <TRow>
          <TCell header label="Reference">
            Reference
          </TCell>
          <TCell header label="Mode">
            Mode
          </TCell>
          <TCell header label="Status">
            Status
          </TCell>
          <TCell header label="Amount">
            Amount
          </TCell>
          <TCell header label="Date">
            Date
          </TCell>
        </TRow>
      </THead>
      <TBody>
        {attempts.map((attempt) => (
          <TRow key={attempt.reference}>
            <TCell label="Reference" className="font-mono text-caption">
              {attempt.reference}
            </TCell>
            <TCell label="Mode" className="font-mono text-caption uppercase">
              {attempt.mode}
            </TCell>
            <TCell label="Status">
              <StatusPill domain="payment.attempt" status={attempt.status} />
            </TCell>
            <TCell label="Amount" className="font-mono">
              {formatMoney(attempt.amountMinor, attempt.currency)}
            </TCell>
            <TCell label="Date" className="whitespace-nowrap font-mono text-caption">
              {formatInstant(attempt.createdAt, timeZone)}
            </TCell>
          </TRow>
        ))}
      </TBody>
    </Table>
  );
}

function RefundsList({ refunds, timeZone }: { refunds: Refund[]; timeZone: string }) {
  if (refunds.length === 0) {
    return <p className="m-0 font-sans text-body-sm text-slate">No refunds recorded.</p>;
  }
  return (
    <Table label="Recorded refunds">
      <THead>
        <TRow>
          <TCell header label="Amount">
            Amount
          </TCell>
          <TCell header label="Status">
            Status
          </TCell>
          <TCell header label="Seen">
            Seen
          </TCell>
          <TCell header label="Processed">
            Processed
          </TCell>
        </TRow>
      </THead>
      <TBody>
        {refunds.map((refund) => (
          <TRow key={refund.id}>
            <TCell label="Amount" className="font-mono">
              {formatMoney(refund.amountMinor, refund.currency)}
            </TCell>
            <TCell label="Status">
              <StatusPill domain="refund.status" status={refund.status} />
            </TCell>
            <TCell label="Seen" className="whitespace-nowrap font-mono text-caption">
              {formatInstant(refund.createdAt, timeZone)}
            </TCell>
            <TCell label="Processed" className="whitespace-nowrap font-mono text-caption">
              {refund.processedAt ? formatInstant(refund.processedAt, timeZone) : "—"}
            </TCell>
          </TRow>
        ))}
      </TBody>
    </Table>
  );
}

export function ReservationPaymentsCard({
  payments,
  timeZone,
}: {
  payments: ReservationPayments;
  timeZone: string;
}) {
  return (
    <Card size="sm" className="flex min-w-0 flex-col gap-5">
      <SectionHeading as="h2" className={CARD_HEADING}>
        Payments
      </SectionHeading>

      <dl className="m-0 grid grid-cols-[repeat(2,minmax(0,1fr))] gap-4 rounded-card-sm bg-mist p-4">
        <div className="min-w-0">
          <dt>
            <MonoLabel>Paid</MonoLabel>
          </dt>
          <dd className="m-0 mt-1 font-mono text-body text-ink">
            {money(payments.paidMinor, payments.currency)}
          </dd>
        </div>
        <div className="min-w-0">
          <dt>
            <MonoLabel>Refunded</MonoLabel>
          </dt>
          <dd className="m-0 mt-1 font-mono text-body text-ink">
            {refundedMoney(payments.refundedMinor, payments.currency)}
          </dd>
        </div>
      </dl>

      <section aria-labelledby="payment-attempts-heading" className="flex min-w-0 flex-col gap-3">
        <MonoLabel id="payment-attempts-heading" className="text-ink">
          Payment attempts
        </MonoLabel>
        <AttemptsTable attempts={payments.attempts} timeZone={timeZone} />
      </section>

      <section aria-labelledby="recorded-refunds-heading" className="flex min-w-0 flex-col gap-3">
        <MonoLabel id="recorded-refunds-heading" className="text-ink">
          Recorded refunds
        </MonoLabel>
        <RefundsList refunds={payments.refunds} timeZone={timeZone} />
      </section>

      <p className="m-0 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-slate">
        {PAYSTACK_NOTE}
      </p>
    </Card>
  );
}
