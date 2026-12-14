import Link from "next/link";
import type { ReactNode } from "react";

import { todayIn } from "@/lib/dates";
import { Card, MonoLabel, SectionHeading, StatTile, StatusPill } from "@superhost/ui";
import type { NotificationStats, ProviderSetting, RouteStatus } from "@superhost/validation";

import {
  costLines,
  deliveryTiles,
  lastEventText,
  problemSentences,
  providerStateLine,
  ROUTE_LABEL,
  statsRange,
} from "../overview";
import { pillStatus, PROVIDER_META } from "../providers";
import { getNotificationStats, listNotificationSettings } from "../queries";
import { tabHref } from "../tabs";
import { EffectivePill } from "./notification-pills";

type Loaded<T> = { ok: true; data: T } | { ok: false };

async function load<T>(read: () => Promise<T>): Promise<Loaded<T>> {
  try {
    return { ok: true, data: await read() };
  } catch {
    return { ok: false };
  }
}

const FAILED = "Could not load this. Reload the page to try again.";

export async function OverviewPanel({
  settings,
  timeZone,
}: {
  settings: readonly ProviderSetting[];
  timeZone: string;
}) {
  const range = statsRange(todayIn(timeZone));
  const [routing, stats] = await Promise.all([
    load(listNotificationSettings),
    load(() => getNotificationStats(range)),
  ]);
  const now = new Date();

  return (
    <div className="flex min-w-0 flex-col gap-8">
      <p className="m-0 font-sans text-body-sm text-slate">
        Last 7 days, in {timeZone.replaceAll("_", " ")} time.
      </p>

      <section
        aria-label="Delivery, last 7 days"
        className="grid min-w-0 gap-4 sm:grid-cols-2 xl:grid-cols-4"
      >
        {stats.ok ? (
          <Tiles stats={stats.data} />
        ) : (
          <p className="m-0 font-sans text-body-sm text-danger">{FAILED}</p>
        )}
      </section>

      <Card
        as="section"
        size="sm"
        aria-labelledby="channel-health"
        className="flex min-w-0 flex-col gap-4"
      >
        <SectionHeading
          as="h2"
          id="channel-health"
          className="text-subheading-lg md:text-subheading-lg"
        >
          Channel health
        </SectionHeading>
        {routing.ok ? (
          <RouteList routes={routing.data.routes} />
        ) : (
          <p className="m-0 font-sans text-body-sm text-danger">{FAILED}</p>
        )}
      </Card>

      <div className="grid min-w-0 gap-6 lg:grid-cols-2">
        <Card
          as="section"
          size="sm"
          aria-labelledby="webhooks"
          className="flex min-w-0 flex-col gap-4"
        >
          <SectionHeading
            as="h2"
            id="webhooks"
            className="text-subheading-lg md:text-subheading-lg"
          >
            Webhooks
          </SectionHeading>
          <WebhookRows settings={settings} now={now} timeZone={timeZone} />
        </Card>

        <Card
          as="section"
          size="sm"
          aria-labelledby="provider-states"
          className="flex min-w-0 flex-col gap-4"
        >
          <SectionHeading
            as="h2"
            id="provider-states"
            className="text-subheading-lg md:text-subheading-lg"
          >
            Providers
          </SectionHeading>
          <ul className="m-0 flex list-none flex-col p-0">
            {settings.map((setting) => (
              <li
                key={setting.provider}
                className="flex flex-col gap-2 border-t border-mortar py-4 first:border-t-0 first:pt-0"
              >
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <span className="font-sans text-body font-medium text-ink">
                    {PROVIDER_META[setting.provider].name}
                  </span>
                  <StatusPill domain="provider" status={pillStatus(setting)} />
                </div>
                <p className="m-0 font-sans text-body-sm text-slate">
                  {providerStateLine(pillStatus(setting))}
                </p>
              </li>
            ))}
          </ul>
        </Card>
      </div>
    </div>
  );
}

function Tiles({ stats }: { stats: NotificationStats }) {
  const tiles = deliveryTiles(stats);
  const lines = costLines(tiles.costs);
  return (
    <>
      <StatTile
        label="Messages sent"
        value={tiles.sent}
        sub={tiles.pending > 0 ? `${tiles.pending} still on the way` : undefined}
      />
      <StatTile
        label="Delivered"
        value={tiles.percent === null ? "—" : `${tiles.percent}%`}
        sub={
          tiles.final === 0
            ? "No message has a final status yet"
            : `${tiles.delivered} of ${tiles.final} with a final status`
        }
      />
      <StatTile
        label="Not delivered"
        value={tiles.notDelivered}
        sub="Failed, undelivered, expired or bounced"
      />
      <StatTile label="SMS cost" mono value={costFigure(lines)} />
    </>
  );
}

function costFigure(lines: readonly string[]): ReactNode {
  return (
    <span className="flex flex-col gap-1">
      {lines.map((line) => (
        <span key={line}>{line}</span>
      ))}
    </span>
  );
}

function RouteList({ routes }: { routes: readonly RouteStatus[] }) {
  return (
    <ul className="m-0 flex list-none flex-col p-0">
      {routes.map((route) => (
        <li
          key={route.route}
          className="flex flex-col gap-2 border-t border-mortar py-4 first:border-t-0 first:pt-0"
        >
          <div className="flex flex-wrap items-center justify-between gap-3">
            <span className="font-sans text-body font-medium text-ink">
              {ROUTE_LABEL[route.route]}
            </span>
            <EffectivePill effective={route.effective} />
          </div>
          {problemSentences(route).map((sentence) => (
            <p key={sentence} className="m-0 font-sans text-body-sm text-slate">
              {sentence}
            </p>
          ))}
        </li>
      ))}
    </ul>
  );
}

function WebhookRows({
  settings,
  now,
  timeZone,
}: {
  settings: readonly ProviderSetting[];
  now: Date;
  timeZone: string;
}) {
  const hooks = settings.filter(
    (setting) => setting.provider === "appstract_sms" || setting.provider === "onesignal",
  );
  return (
    <ul className="m-0 flex list-none flex-col p-0">
      {hooks.map((setting) => (
        <li
          key={setting.provider}
          className="flex flex-wrap items-center justify-between gap-3 border-t border-mortar py-4 first:border-t-0 first:pt-0"
        >
          <div className="flex min-w-0 flex-col gap-1">
            <span className="font-sans text-body font-medium text-ink">
              {PROVIDER_META[setting.provider].name}
            </span>
            <MonoLabel>Last event</MonoLabel>
            <span className="font-mono text-caption text-ink">
              {lastEventText(setting.webhook?.lastReceivedAt ?? null, now, timeZone)}
            </span>
          </div>
          <Link
            href={tabHref("providers", `provider-${setting.provider}`)}
            className="inline-flex min-h-11 items-center font-sans text-body-sm font-medium text-ink underline underline-offset-4"
          >
            Set up
          </Link>
        </li>
      ))}
    </ul>
  );
}
