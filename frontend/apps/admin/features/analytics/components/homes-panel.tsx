import { MeterBar, MonoLabel } from "@superhost/ui";

import { formatCount, formatPercent, kindLabel } from "../format";
import { PANEL_STACK, REPORT_NAME, REPORT_NUMBER } from "../layout";
import type { PropertiesReport, ReportResult } from "../types";
import { ReportEmpty, ReportError, ReportSection } from "./report-layout";
import {
  ReportBody,
  ReportCell,
  ReportHead,
  ReportHeaderCell,
  ReportRow,
  ReportTable,
} from "./report-table";

export function HomesPanel({ result }: { result: ReportResult<PropertiesReport> }) {
  if (result.kind === "error") return <ReportError message={result.message} />;
  const rows = result.report.data;
  if (rows.length === 0) return <ReportEmpty />;

  const busiest = Math.max(1, ...rows.map((row) => row.views));

  return (
    <div className={PANEL_STACK}>
      <ReportSection title="Home performance">
        <MonoLabel className="mb-4">Sorted by views</MonoLabel>
        <ReportTable label="Homes" mobileLayout="stacked">
          <ReportHead>
            <ReportRow>
              <ReportHeaderCell className={REPORT_NAME}>Name</ReportHeaderCell>
              <ReportHeaderCell>Kind</ReportHeaderCell>
              <ReportHeaderCell className="min-w-32">Views</ReportHeaderCell>
              <ReportHeaderCell className={REPORT_NUMBER}>Visitors</ReportHeaderCell>
              <ReportHeaderCell className={REPORT_NUMBER}>Booking starts</ReportHeaderCell>
              <ReportHeaderCell className={REPORT_NUMBER}>Requests</ReportHeaderCell>
              <ReportHeaderCell className={REPORT_NUMBER}>Confirmed</ReportHeaderCell>
              <ReportHeaderCell className={REPORT_NUMBER}>Paid</ReportHeaderCell>
              <ReportHeaderCell className={REPORT_NUMBER}>Conversion %</ReportHeaderCell>
            </ReportRow>
          </ReportHead>
          <ReportBody>
            {rows.map((row) => (
              <ReportRow key={row.propertyId}>
                <ReportCell label="Name" className={`${REPORT_NAME} font-medium`}>
                  {row.name}
                </ReportCell>
                <ReportCell label="Kind">{kindLabel(row.kind)}</ReportCell>
                <ReportCell className="min-w-32 max-md:col-span-2">
                  <MeterBar
                    label="Views"
                    value={row.views}
                    max={busiest}
                    valueText={formatCount(row.views)}
                  />
                </ReportCell>
                <ReportCell label="Visitors" className={REPORT_NUMBER}>
                  {formatCount(row.visitors)}
                </ReportCell>
                <ReportCell label="Booking starts" className={REPORT_NUMBER}>
                  {formatCount(row.bookingStarts)}
                </ReportCell>
                <ReportCell label="Requests" className={REPORT_NUMBER}>
                  {formatCount(row.requests)}
                </ReportCell>
                <ReportCell label="Confirmed" className={REPORT_NUMBER}>
                  {formatCount(row.confirmed)}
                </ReportCell>
                <ReportCell label="Paid" className={REPORT_NUMBER}>
                  {formatCount(row.paid)}
                </ReportCell>
                <ReportCell label="Conversion %" className={REPORT_NUMBER}>
                  {formatPercent(row.conversionPercent)}
                </ReportCell>
              </ReportRow>
            ))}
          </ReportBody>
        </ReportTable>
      </ReportSection>
    </div>
  );
}
