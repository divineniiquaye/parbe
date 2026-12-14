/* The page's tabs (design-tokens.md §9.2). The state lives in `?tab=`; anything unknown reads as the Overview. */

export const INTEGRATION_TABS = ["overview", "providers", "routing", "delivery-log"] as const;
export type IntegrationTab = (typeof INTEGRATION_TABS)[number];

export const TAB_LABEL: Record<IntegrationTab, string> = {
  overview: "Overview",
  providers: "Providers",
  routing: "Routing",
  "delivery-log": "Delivery log",
};

export const DEFAULT_TAB: IntegrationTab = "overview";

const PATH = "/settings/integrations";

export function parseIntegrationTab(raw: string | string[] | undefined): IntegrationTab {
  const value = Array.isArray(raw) ? undefined : raw;
  return INTEGRATION_TABS.find((tab) => tab === value) ?? DEFAULT_TAB;
}

export function tabHref(tab: IntegrationTab, anchor?: string): string {
  const base = tab === DEFAULT_TAB ? PATH : `${PATH}?tab=${tab}`;
  return anchor ? `${base}#${anchor}` : base;
}
