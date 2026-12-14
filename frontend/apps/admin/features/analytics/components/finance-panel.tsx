import type { ReactNode } from "react";

import { Card, EmptyState, MonoLabel, StatTile } from "@superhost/ui";
import {
  EXPENSE_CATEGORY_LABEL,
  EXPENSE_GROUP_LABEL,
  formatAnalyticsAmount,
} from "@superhost/validation";

import {
  FINANCE_CARD_NOTE,
  FINANCE_EMPTY,
  FINANCE_TILES,
  financeDailyRows,
  financeRowsFor,
  type FinanceTileKey,
  financeTileValues,
} from "../finance";
import { countLabel } from "../format";
import { PANEL_STACK, REPORT_NAME, REPORT_NUMBER, TILE_GRID } from "../layout";
import type {
  FinanceCurrencyTotals,
  FinancePropertyRow,
  FinanceReport,
  ReportResult,
} from "../types";
import { FinanceForbidden } from "./finance-forbidden";
import { MoneyBarChart } from "./money-bar-chart";
import { ChartCard, ReportEmpty, ReportError, ReportSection } from "./report-layout";
import {
  ReportBody,
  ReportCell,
  ReportHead,
  ReportHeaderCell,
  ReportRow,
  ReportTable,
} from "./report-table";

function tileSub(key: FinanceTileKey, copy: string, totals: FinanceCurrencyTotals): ReactNode {
  if (key !== "cancelledAfterPayment") return copy;
  const { count, keptMinor } = totals.cancelledAfterPayment;
  const kept = formatAnalyticsAmount(keptMinor, totals.currency);
  return (
    <>
      {copy}
      <span className="block">{`${countLabel(count, "stay", "stays")} · kept ${kept}`}</span>
    </>
  );
}

function PropertyTable({
  currency,
  rows,
}: {
  currency: string;
  rows: readonly FinancePropertyRow[];
}) {
  if (rows.length === 0) return <ReportEmpty />;
  const money = (amountMinor: number) => formatAnalyticsAmount(amountMinor, currency);
  return (
    <ReportTable label={`By property in ${currency}`} mobileLayout="stacked">
      <ReportHead>
        <ReportRow>
          <ReportHeaderCell className={REPORT_NAME}>Property</ReportHeaderCell>
          <ReportHeaderCell className={REPORT_NUMBER}>Collected</ReportHeaderCell>
          <ReportHeaderCell className={REPORT_NUMBER}>Refunds</ReportHeaderCell>
          <ReportHeaderCell className={REPORT_NUMBER}>Running costs</ReportHeaderCell>
          <ReportHeaderCell className={REPORT_NUMBER}>Net after costs</ReportHeaderCell>
        </ReportRow>
      </ReportHead>
      <ReportBody>
        {rows.map((row) => (
          <ReportRow key={row.propertyId}>
            <ReportCell label="Property" className={`${REPORT_NAME} font-medium`}>
              {row.propertyName}
            </ReportCell>
            <ReportCell label="Collected" className={REPORT_NUMBER}>
              {money(row.collectedMinor)}
            </ReportCell>
            <ReportCell label="Refunds" className={REPORT_NUMBER}>
              {money(row.refundedMinor)}
            </ReportCell>
            <ReportCell label="Running costs" className={REPORT_NUMBER}>
              {money(row.expensesMinor)}
            </ReportCell>
            <ReportCell label="Net after costs" className={REPORT_NUMBER}>
              {money(row.netAfterCostsMinor)}
            </ReportCell>
          </ReportRow>
        ))}
      </ReportBody>
    </ReportTable>
  );
}

function CategoryTable({ report, currency }: { report: FinanceReport; currency: string }) {
  const rows = financeRowsFor(report.byCategory, currency);
  if (rows.length === 0) return <ReportEmpty />;
  return (
    <ReportTable label={`By cost category in ${currency}`} mobileLayout="stacked">
      <ReportHead>
        <ReportRow>
          <ReportHeaderCell className={REPORT_NAME}>Category</ReportHeaderCell>
          <ReportHeaderCell>Group</ReportHeaderCell>
          <ReportHeaderCell className={REPORT_NUMBER}>Amount</ReportHeaderCell>
        </ReportRow>
      </ReportHead>
      <ReportBody>
        {rows.map((row) => (
          <ReportRow key={row.category}>
            <ReportCell label="Category" className={`${REPORT_NAME} font-medium`}>
              {EXPENSE_CATEGORY_LABEL[row.category]}
            </ReportCell>
            <ReportCell label="Group">{EXPENSE_GROUP_LABEL[row.group]}</ReportCell>
            <ReportCell label="Amount" className={REPORT_NUMBER}>
              {formatAnalyticsAmount(row.expensesMinor, currency)}
            </ReportCell>
          </ReportRow>
        ))}
      </ReportBody>
    </ReportTable>
  );
}

function CurrencyFinance({
  report,
  totals,
}: {
  report: FinanceReport;
  totals: FinanceCurrencyTotals;
}) {
  const currency = totals.currency;
  const values = financeTileValues(totals);
  return (
    <section aria-label={`Finance in ${currency}`} className={PANEL_STACK}>
      <MonoLabel className="text-subheading">{currency}</MonoLabel>
      <div className={TILE_GRID}>
        {FINANCE_TILES.map((tile) => (
          <StatTile
            key={tile.key}
            label={tile.label}
            value={values[tile.key]}
            sub={tileSub(tile.key, tile.sub, totals)}
            size="sm"
            mono
          />
        ))}
      </div>
      <ChartCard title="Money in and money out">
        <MoneyBarChart
          currency={currency}
          data={financeDailyRows(report.daily, currency)}
          title={`Money in and money out in ${currency}`}
        />
      </ChartCard>
      <ReportSection title="By property">
        <PropertyTable currency={currency} rows={financeRowsFor(report.byProperty, currency)} />
      </ReportSection>
      <ReportSection title="By cost category">
        <CategoryTable report={report} currency={currency} />
      </ReportSection>
    </section>
  );
}

export function FinancePanel({ result }: { result: ReportResult<FinanceReport> }) {
  if (result.kind === "error") {
    return result.forbidden ? <FinanceForbidden /> : <ReportError message={result.message} />;
  }
  const report = result.report;
  if (report.byCurrency.length === 0) {
    return <EmptyState label="No data">{FINANCE_EMPTY}</EmptyState>;
  }

  return (
    <div className={PANEL_STACK}>
      <Card
        tone="mist"
        size="sm"
        className="grid min-w-0 gap-x-6 gap-y-2 sm:grid-cols-[auto_minmax(0,1fr)] sm:items-center"
      >
        <MonoLabel>Per currency</MonoLabel>
        <p className="m-0 min-w-0 font-sans text-body-sm text-slate">{FINANCE_CARD_NOTE}</p>
      </Card>
      {report.byCurrency.map((totals) => (
        <CurrencyFinance key={totals.currency} report={report} totals={totals} />
      ))}
    </div>
  );
}
