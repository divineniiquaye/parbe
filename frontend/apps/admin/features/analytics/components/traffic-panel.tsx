import {
  BarChart,
  type BarChartRow,
  type BarChartSeries,
  type BarValueFormat,
  StatTile,
} from "@superhost/ui";

import {
  countryName,
  deviceLabel,
  formatAnalyticsDay,
  formatCount,
  formatPagesPerVisitor,
} from "../format";
import {
  PANEL_STACK,
  REPORT_GRID,
  REPORT_NAME,
  REPORT_NUMBER,
  TILE_GRID,
  TILE_SPAN_TWO,
  TRAFFIC_FEATURE_GRID,
} from "../layout";
import type {
  CountryRow,
  DeviceRow,
  ReferrerRow,
  ReportResult,
  TopPage,
  TrafficReport,
} from "../types";
import { ChartCard, ReportEmpty, ReportError, ReportSection } from "./report-layout";
import {
  ReportBody,
  ReportCell,
  ReportHead,
  ReportHeaderCell,
  ReportRow,
  ReportTable,
} from "./report-table";

const SERIES = [
  { name: "Visitors", tone: "ink" },
  { name: "Page views", tone: "terracotta" },
] as const satisfies readonly [BarChartSeries, BarChartSeries];

const COUNT_FORMAT: BarValueFormat = { maximumFractionDigits: 0 };

function TopPagesTable({ rows }: { rows: readonly TopPage[] }) {
  if (rows.length === 0) return <ReportEmpty />;
  return (
    <ReportTable label="Top pages">
      <ReportHead>
        <ReportRow>
          <ReportHeaderCell className={REPORT_NAME}>Page</ReportHeaderCell>
          <ReportHeaderCell className={REPORT_NUMBER}>Page views</ReportHeaderCell>
          <ReportHeaderCell className={REPORT_NUMBER}>Visitors</ReportHeaderCell>
        </ReportRow>
      </ReportHead>
      <ReportBody>
        {rows.map((row) => (
          <ReportRow key={row.path}>
            <ReportCell label="Page" className={REPORT_NAME}>
              {row.path}
            </ReportCell>
            <ReportCell label="Page views" className={REPORT_NUMBER}>
              {formatCount(row.pageViews)}
            </ReportCell>
            <ReportCell label="Visitors" className={REPORT_NUMBER}>
              {formatCount(row.visitors)}
            </ReportCell>
          </ReportRow>
        ))}
      </ReportBody>
    </ReportTable>
  );
}

function ReferrersTable({ rows }: { rows: readonly ReferrerRow[] }) {
  if (rows.length === 0) return <ReportEmpty />;
  return (
    <ReportTable label="Referrers">
      <ReportHead>
        <ReportRow>
          <ReportHeaderCell className={REPORT_NAME}>Referrer</ReportHeaderCell>
          <ReportHeaderCell className={REPORT_NUMBER}>Visitors</ReportHeaderCell>
        </ReportRow>
      </ReportHead>
      <ReportBody>
        {rows.map((row) => (
          <ReportRow key={row.host ?? "direct"}>
            <ReportCell label="Referrer" className={REPORT_NAME}>
              {row.host ?? "Direct or unknown"}
            </ReportCell>
            <ReportCell label="Visitors" className={REPORT_NUMBER}>
              {formatCount(row.visitors)}
            </ReportCell>
          </ReportRow>
        ))}
      </ReportBody>
    </ReportTable>
  );
}

function CountriesTable({ rows }: { rows: readonly CountryRow[] }) {
  if (rows.length === 0) return <ReportEmpty />;
  return (
    <ReportTable label="Countries">
      <ReportHead>
        <ReportRow>
          <ReportHeaderCell className={REPORT_NAME}>Country</ReportHeaderCell>
          <ReportHeaderCell className={REPORT_NUMBER}>Visitors</ReportHeaderCell>
        </ReportRow>
      </ReportHead>
      <ReportBody>
        {rows.map((row) => (
          <ReportRow key={row.countryCode ?? "unknown"}>
            <ReportCell label="Country" className={REPORT_NAME}>
              {countryName(row.countryCode)}
            </ReportCell>
            <ReportCell label="Visitors" className={REPORT_NUMBER}>
              {formatCount(row.visitors)}
            </ReportCell>
          </ReportRow>
        ))}
      </ReportBody>
    </ReportTable>
  );
}

function DevicesTable({ rows }: { rows: readonly DeviceRow[] }) {
  return (
    <ReportTable label="Devices">
      <ReportHead>
        <ReportRow>
          <ReportHeaderCell className={REPORT_NAME}>Device</ReportHeaderCell>
          <ReportHeaderCell className={REPORT_NUMBER}>Visitors</ReportHeaderCell>
        </ReportRow>
      </ReportHead>
      <ReportBody>
        {rows.map((row) => (
          <ReportRow key={row.device}>
            <ReportCell label="Device" className={REPORT_NAME}>
              {deviceLabel(row.device)}
            </ReportCell>
            <ReportCell label="Visitors" className={REPORT_NUMBER}>
              {formatCount(row.visitors)}
            </ReportCell>
          </ReportRow>
        ))}
      </ReportBody>
    </ReportTable>
  );
}

function chartRowsFor(report: TrafficReport): BarChartRow[] {
  return report.daily.map((day) => ({
    label: formatAnalyticsDay(day.date),
    values: [day.visitors, day.pageViews],
  }));
}

export function TrafficPanel({ result }: { result: ReportResult<TrafficReport> }) {
  if (result.kind === "error") return <ReportError message={result.message} />;
  const report = result.report;

  const tiles = (
    <div className={TILE_GRID}>
      <StatTile
        label="Visitors"
        value={formatCount(report.totals.visitors)}
        size="sm"
        mono
        className={TILE_SPAN_TWO}
      />
      <StatTile
        label="Page views"
        value={formatCount(report.totals.pageViews)}
        size="sm"
        mono
        className={TILE_SPAN_TWO}
      />
      <StatTile
        label="Pages per visitor"
        value={formatPagesPerVisitor(report.totals.pageViews, report.totals.visitors)}
        size="sm"
        mono
        className={TILE_SPAN_TWO}
      />
    </div>
  );

  if (report.totals.visitors === 0 && report.totals.pageViews === 0) {
    return (
      <div className={PANEL_STACK}>
        {tiles}
        <ReportEmpty />
      </div>
    );
  }

  const chartRows = chartRowsFor(report);

  return (
    <div className={PANEL_STACK}>
      {tiles}
      <div className={TRAFFIC_FEATURE_GRID}>
        <ChartCard title="Visitors and page views">
          <BarChart
            title="Daily visitors and page views"
            data={chartRows}
            series={SERIES}
            valueFormat={COUNT_FORMAT}
          />
        </ChartCard>
        <ReportSection title="Top pages">
          <TopPagesTable rows={report.topPages} />
        </ReportSection>
      </div>
      <div className={REPORT_GRID}>
        <ReportSection title="Referrers">
          <ReferrersTable rows={report.referrers} />
        </ReportSection>
        <ReportSection title="Countries">
          <CountriesTable rows={report.countries} />
        </ReportSection>
        <ReportSection title="Devices">
          <DevicesTable rows={report.devices} />
        </ReportSection>
      </div>
    </div>
  );
}
