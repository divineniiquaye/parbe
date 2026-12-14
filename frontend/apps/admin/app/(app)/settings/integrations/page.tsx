import type { Metadata } from "next";

import {
  integrationAccess,
  IntegrationTabs,
  parseIntegrationTab,
  parseLogFilters,
  parseLogParam,
} from "@/features/integrations";
import {
  DeliveryLogPanel,
  headerActions,
  listIntegrations,
  OverviewPanel,
  ProvidersPanel,
  RoutingPanel,
} from "@/features/integrations/server";
import { type Crumb, ForbiddenState, PageHeader } from "@/features/shell";
import { todayIn } from "@/lib/dates";
import { getOrg, getOrgContext } from "@/lib/org";

export const metadata: Metadata = { title: "Integrations" };

const CRUMBS: Crumb[] = [{ label: "Settings", href: "/settings" }, { label: "Integrations" }];

export default async function IntegrationsPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const context = await getOrgContext();
  const access = integrationAccess(context.role);
  if (access === "forbidden") {
    return (
      <>
        <PageHeader crumbs={CRUMBS} title="Integrations" />
        <ForbiddenState what="integrations" />
      </>
    );
  }

  const owner = access === "edit";
  const params = await searchParams;
  const tab = parseIntegrationTab(params.tab);
  const filters = parseLogFilters(params);
  const log = parseLogParam(params.log);
  const [settings, org] = await Promise.all([listIntegrations(), getOrg()]);
  const today = todayIn(org.timezone);

  return (
    <>
      <PageHeader crumbs={CRUMBS} title="Integrations" actions={headerActions(owner, settings)} />

      <div className="flex min-w-0 flex-col gap-6">
        <p className="m-0 font-sans text-body-sm text-slate">
          Email, text messages, push notifications and payments.
        </p>
        {owner ? null : (
          <p className="m-0 font-sans text-body-sm text-slate">
            Only an owner can change integrations.
          </p>
        )}

        <IntegrationTabs tab={tab}>
          {tab === "providers" ? (
            <ProvidersPanel settings={settings} owner={owner} timeZone={org.timezone} />
          ) : tab === "routing" ? (
            <RoutingPanel owner={owner} />
          ) : tab === "delivery-log" ? (
            <DeliveryLogPanel filters={filters} log={log} timeZone={org.timezone} today={today} />
          ) : (
            <OverviewPanel settings={settings} timeZone={org.timezone} />
          )}
        </IntegrationTabs>
      </div>
    </>
  );
}
