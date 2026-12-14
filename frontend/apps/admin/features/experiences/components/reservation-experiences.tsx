"use client";

import { useCallback, useState } from "react";

import { formatMoney } from "@/lib/money";
import type { StaffRole } from "@/lib/roles";
import { Card, SectionHeading, Tag } from "@superhost/ui";

import { paymentStartedFromStatus, quoteGate } from "../quote";
import type { QuoteStatus, StaffExperience } from "../types";
import { QuoteControls } from "./quote-controls";

const STATUS_LABEL: Record<QuoteStatus, string> = {
  fixed: "Fixed",
  pending: "Pending",
  quoted: "Quoted",
  declined: "Declined",
};

const STATUS_CLASS: Record<QuoteStatus, string> = {
  fixed: "bg-mist text-slate",
  pending: "bg-terracotta text-ink",
  quoted: "bg-sandy text-ink",
  declined: "bg-mist text-slate line-through",
};

function priceLine(item: StaffExperience): string {
  if (item.status === "declined") return "Not charged";
  if (item.priceMinor === null) return "PRICE ON REQUEST";
  return formatMoney(item.priceMinor, item.currency);
}

export function ReservationExperiences({
  reservationId,
  status,
  paymentStatus,
  experiences,
  experiencesPending,
  role,
}: {
  reservationId: string;
  status: string;
  paymentStatus: string;
  experiences: StaffExperience[];
  experiencesPending: boolean;
  role: StaffRole;
}) {
  // A 409 payment_started arrives after the page rendered; from then on the whole card is read-only.
  const [refusedAsStarted, setRefusedAsStarted] = useState(false);
  const paymentStarted = refusedAsStarted || paymentStartedFromStatus(paymentStatus);
  const gate = quoteGate(role, status, paymentStarted);
  const pending = experiences.some((item) => item.status === "pending");
  const onPaymentStarted = useCallback(() => setRefusedAsStarted(true), []);

  return (
    <Card size="sm" className="flex min-w-0 flex-col gap-5">
      <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
        Experiences
      </SectionHeading>

      <ul className="m-0 flex list-none flex-col gap-0 p-0">
        {experiences.map((item) => (
          <li
            key={item.id}
            className="flex min-w-0 flex-col gap-2 border-b border-mortar py-5 first:pt-0 last:border-b-0 last:pb-0"
          >
            <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
              <p className="m-0 break-words font-sans text-body font-medium text-ink">
                {item.title}
              </p>
              <Tag className={STATUS_CLASS[item.status]}>{STATUS_LABEL[item.status]}</Tag>
            </div>
            {item.note ? (
              <p className="m-0 break-words font-sans text-body-sm text-slate">{item.note}</p>
            ) : null}
            <p
              className={
                item.status === "pending"
                  ? "m-0 font-mono text-body-sm uppercase text-slate"
                  : item.priceMinor === null
                    ? "m-0 font-mono text-body-sm text-slate"
                    : "m-0 font-mono text-body-sm text-ink"
              }
            >
              {priceLine(item)}
            </p>
            {item.status === "pending" && gate.showControls ? (
              <QuoteControls
                reservationId={reservationId}
                addonId={item.id}
                title={item.title}
                currency={item.currency}
                disabled={gate.disabled}
                onPaymentStarted={onPaymentStarted}
              />
            ) : null}
          </li>
        ))}
      </ul>

      {pending && gate.reason ? (
        <p className="m-0 font-sans text-body-sm text-slate">{gate.reason}</p>
      ) : null}
      {experiencesPending && gate.showControls && !gate.disabled ? (
        <p className="m-0 font-sans text-body-sm text-slate">
          The guest cannot pay until every price is set.
        </p>
      ) : null}
    </Card>
  );
}
