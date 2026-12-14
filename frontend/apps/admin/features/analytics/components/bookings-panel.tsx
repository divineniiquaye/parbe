import { Card, MeterBar, SectionHeading, StatTile } from "@superhost/ui";
import { formatAnalyticsAmount } from "@superhost/validation";

import { countLabel, formatCount, formatPercent, sourceLabel } from "../format";
import { PANEL_STACK, REPORT_NAME, REPORT_NUMBER, TILE_GRID } from "../layout";
import type { Funnel, OperationsReport, ReportResult } from "../types";
import { CARD_HEADING, ReportEmpty, ReportError, ReportSection } from "./report-layout";
import {
  ReportBody,
  ReportCell,
  ReportHead,
  ReportHeaderCell,
  ReportRow,
  ReportTable,
} from "./report-table";

interface FunnelStep {
  label: string;
  value: number;
}

function funnelSteps(funnel: Funnel): FunnelStep[] {
  return [
    { label: "Property views", value: funnel.propertyViews },
    { label: "Booking starts", value: funnel.bookingStarts },
    { label: "Requests", value: funnel.requests },
    { label: "Confirmed", value: funnel.confirmed },
    { label: "Paid", value: funnel.paid },
    { label: "Completed", value: funnel.completed },
  ];
}

function stepValueText(steps: readonly FunnelStep[], index: number): string {
  const value = steps[index]?.value ?? 0;
  if (index === 0) return formatCount(value);
  const previous = steps[index - 1]?.value ?? 0;
  return `${formatCount(value)} · ${previous > 0 ? formatPercent((value / previous) * 100) : "—"}`;
}

function isQuiet(report: OperationsReport): boolean {
  const funnel = report.funnel;
  return (
    funnel.propertyViews === 0 &&
    funnel.bookingStarts === 0 &&
    funnel.requests === 0 &&
    funnel.confirmed === 0 &&
    funnel.paid === 0 &&
    funnel.completed === 0 &&
    report.occupancy.bookedNights === 0 &&
    report.revenue.length === 0 &&
    report.reviews.submitted === 0 &&
    report.reviews.published === 0 &&
    report.chat.conversations === 0
  );
}

function reviewsSub(report: OperationsReport): string {
  const reviews = report.reviews;
  if (reviews.average === null) return "No reviews yet";
  return `${formatCount(reviews.published)} published · Average ${reviews.average.toFixed(1)}`;
}

function chatSub(report: OperationsReport): string {
  const chat = report.chat;
  const reply =
    chat.medianFirstReplyMinutes === null
      ? "No staff reply yet"
      : `Median first reply ${formatCount(chat.medianFirstReplyMinutes)} min`;
  return `${reply} · ${countLabel(chat.escalations, "escalation", "escalations")}`;
}

export function BookingsPanel({ result }: { result: ReportResult<OperationsReport> }) {
  if (result.kind === "error") return <ReportError message={result.message} />;
  const report = result.report;
  if (isQuiet(report)) return <ReportEmpty />;

  const steps = funnelSteps(report.funnel);
  const busiest = Math.max(1, ...steps.map((step) => step.value));

  return (
    <div className={PANEL_STACK}>
      <div className={TILE_GRID}>
        <StatTile
          label="Occupancy"
          value={formatPercent(report.occupancy.percent)}
          sub={`${formatCount(report.occupancy.bookedNights)} of ${formatCount(report.occupancy.availableNights)} nights booked`}
          size="sm"
          mono
        />
        {report.revenue.map((row) => (
          <StatTile
            key={row.currency}
            label={`Revenue · ${row.currency}`}
            value={formatAnalyticsAmount(row.netMinor, row.currency)}
            sub={`Paid ${formatAnalyticsAmount(row.paidMinor, row.currency)} · Refunded ${formatAnalyticsAmount(row.refundedMinor, row.currency)}`}
            size="sm"
            mono
            className="xl:col-span-2"
          />
        ))}
        <StatTile
          label="Reviews"
          value={formatCount(report.reviews.submitted)}
          sub={reviewsSub(report)}
          size="sm"
          mono
        />
        <StatTile
          label="Chat"
          value={formatCount(report.chat.conversations)}
          sub={chatSub(report)}
          size="sm"
          mono
        />
      </div>

      <Card size="sm" className="flex min-w-0 flex-col gap-4">
        <SectionHeading as="h2" className={CARD_HEADING}>
          Funnel
        </SectionHeading>
        <div className="flex flex-col gap-4">
          {steps.map((step, index) => (
            <MeterBar
              key={step.label}
              label={step.label}
              value={step.value}
              max={busiest}
              valueText={stepValueText(steps, index)}
            />
          ))}
        </div>
      </Card>

      <ReportSection title="Requests by source">
        <ReportTable label="Requests by source">
          <ReportHead>
            <ReportRow>
              <ReportHeaderCell className={REPORT_NAME}>Source</ReportHeaderCell>
              <ReportHeaderCell className={REPORT_NUMBER}>Count</ReportHeaderCell>
            </ReportRow>
          </ReportHead>
          <ReportBody>
            {report.requestsBySource.map((row) => (
              <ReportRow key={row.source}>
                <ReportCell label="Source" className={REPORT_NAME}>
                  {sourceLabel(row.source)}
                </ReportCell>
                <ReportCell label="Count" className={REPORT_NUMBER}>
                  {formatCount(row.count)}
                </ReportCell>
              </ReportRow>
            ))}
          </ReportBody>
        </ReportTable>
      </ReportSection>
    </div>
  );
}
