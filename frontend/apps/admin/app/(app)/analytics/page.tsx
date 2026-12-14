import type { Metadata } from "next";
import { redirect } from "next/navigation";

import {
  analyticsHref,
  AnalyticsRangePicker,
  type AnalyticsTab,
  AnalyticsTabs,
  BookingsPanel,
  FinanceForbidden,
  FinancePanel,
  HomesPanel,
  legacyPaymentsHref,
  parseAnalyticsTab,
  TrafficPanel,
} from "@/features/analytics";
import { getAnalyticsReports } from "@/features/analytics/server";
import { ForbiddenState, PageHeader } from "@/features/shell";
import { todayIn } from "@/lib/dates";
import { getOrg, getOrgContext } from "@/lib/org";
import { canSeeAnalytics } from "@/lib/roles";
import { Card, MonoLabel } from "@superhost/ui";
import { type AnalyticsRange, parseAnalyticsRange } from "@superhost/validation";

export const metadata: Metadata = { title: "Analytics" };

const ESTIMATE_NOTE =
  "Visitors are counted once per day per browser without cookies. Figures are estimates.";

type Search = Record<string, string | string[] | undefined>;

function tabHrefs(range: AnalyticsRange): Record<AnalyticsTab, string> {
  return {
    traffic: analyticsHref("traffic", range),
    homes: analyticsHref("homes", range),
    finance: analyticsHref("finance", range),
    bookings: analyticsHref("bookings", range),
  };
}

function rangePicker(range: AnalyticsRange, today: string, tab: AnalyticsTab) {
  return (
    <div className="w-full min-w-0 sm:w-80">
      <AnalyticsRangePicker value={range} today={today} tab={tab} />
    </div>
  );
}

export default async function AnalyticsPage({ searchParams }: { searchParams: Promise<Search> }) {
  const raw = await searchParams;
  const legacy = legacyPaymentsHref(raw);
  if (legacy) redirect(legacy);

  const context = await getOrgContext();
  if (!canSeeAnalytics(context.role)) {
    return (
      <>
        <PageHeader title="Analytics" />
        {parseAnalyticsTab(raw.tab) === "finance" ? (
          <FinanceForbidden />
        ) : (
          <ForbiddenState what="analytics" />
        )}
      </>
    );
  }

  const org = await getOrg();
  const today = todayIn(org.timezone);
  const { range, problem } = parseAnalyticsRange(raw, today);
  const tab = parseAnalyticsTab(raw.tab);
  const reports = await getAnalyticsReports(range);

  const hrefs = tabHrefs(range);

  const panel =
    tab === "homes" ? (
      <HomesPanel result={reports.properties} />
    ) : tab === "finance" ? (
      <FinancePanel result={reports.finance} />
    ) : tab === "bookings" ? (
      <BookingsPanel result={reports.operations} />
    ) : (
      <TrafficPanel result={reports.traffic} />
    );

  return (
    <>
      <PageHeader title="Analytics" actions={rangePicker(range, today, tab)} />
      <Card
        tone="mist"
        size="sm"
        className="mb-6 grid min-w-0 gap-x-6 gap-y-2 sm:grid-cols-[auto_minmax(0,1fr)] sm:items-center"
      >
        <MonoLabel>Estimate</MonoLabel>
        <p className="m-0 min-w-0 font-sans text-body-sm text-slate">{ESTIMATE_NOTE}</p>
      </Card>
      {problem ? (
        <p
          role="status"
          className="mb-6 rounded-card-sm bg-mist p-4 font-sans text-body-sm text-ink"
        >
          {problem}
        </p>
      ) : null}
      <AnalyticsTabs value={tab} hrefs={hrefs} />
      {panel}
    </>
  );
}
