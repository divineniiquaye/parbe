import type { Metadata } from "next";
import { headers } from "next/headers";
import Link from "next/link";

import {
  CleaningRows,
  DeviceCodeNotice,
  FillGrid,
  getDashboard,
  hasProperties,
  OccupancyTile,
  PendingRequestsPanel,
  StatTile,
  StayList,
  TicketRows,
} from "@/features/dashboard";
import { PageHeader } from "@/features/shell";
import { auth } from "@/lib/auth";
import { formatDay, todayIn } from "@/lib/dates";
import { getOrg, getOrgContext } from "@/lib/org";
import { canManage, canOperateStays, canSeeCleaning } from "@/lib/roles";
import { ButtonLink, Card, EmptyState, SectionHeading } from "@superhost/ui";

export const metadata: Metadata = { title: "Dashboard" };

// Constant elements: react-perf (jsx-no-jsx-as-prop) flags JSX built inside the render.
const NEW_RESERVATION = (
  <ButtonLink as={Link} href="/reservations/new" variant="ghost" size="sm">
    New reservation
  </ButtonLink>
);
const ADD_FIRST_PROPERTY = (
  <ButtonLink as={Link} href="/properties/new" size="sm">
    Add your first property
  </ButtonLink>
);

function urgentHint(urgent: number) {
  return urgent > 0 ? (
    <span className="font-mono text-caption uppercase">{urgent} urgent</span>
  ) : (
    "Nothing urgent"
  );
}

const MORE_LINK_CLASS =
  "inline-flex min-h-11 items-center font-sans text-body-sm font-medium text-ink underline underline-offset-4";

export default async function DashboardPage() {
  const [context, org, session] = await Promise.all([
    getOrgContext(),
    getOrg(),
    auth.api.getSession({ headers: await headers() }),
  ]);
  const manager = canManage(context.role);
  const operator = canOperateStays(context.role);
  const seesCleanings = canSeeCleaning(context.role);
  const date = todayIn(org.timezone);
  const [dashboard, anyProperty] = await Promise.all([getDashboard(date), hasProperties()]);

  const urgent = dashboard.openTickets.urgent;

  return (
    <>
      <PageHeader
        title={formatDay(date, { weekday: "long", month: "long", day: "numeric" })}
        actions={manager ? NEW_RESERVATION : null}
      />

      <div className="mb-6">
        <DeviceCodeNotice enabled={session?.user.newDeviceCode === true} />
      </div>

      {!anyProperty ? (
        <div className="mb-6">
          <EmptyState label="Start here" action={manager ? ADD_FIRST_PROPERTY : null}>
            {manager
              ? "Add a property first. Listings, the calendar and cleanings all hang off it."
              : "No properties yet. Your owner, admin or manager adds them."}
          </EmptyState>
        </div>
      ) : null}

      <section aria-label="Today at a glance">
        <FillGrid variant="tiles">
          {operator ? (
            <StatTile
              label="Check-ins"
              value={dashboard.checkIns.length}
              hint="Arriving today"
              href="/reservations"
            />
          ) : null}
          {operator ? (
            <StatTile
              label="Check-outs"
              value={dashboard.checkOuts.length}
              hint="Leaving today"
              href="/reservations"
            />
          ) : null}
          {seesCleanings ? (
            <StatTile
              label="Cleanings due"
              value={dashboard.cleaningsDue.count}
              hint="Due by tomorrow"
              href="/cleaning"
            />
          ) : null}
          <StatTile
            label="Open tickets"
            value={dashboard.openTickets.count}
            hint={urgentHint(urgent)}
            href="/maintenance"
          />
          {manager && dashboard.occupancy ? (
            <OccupancyTile
              percent={dashboard.occupancy.percent}
              bookedNights={dashboard.occupancy.bookedNights}
              availableNights={dashboard.occupancy.availableNights}
            />
          ) : null}
        </FillGrid>
      </section>

      <div className="mt-6">
        <FillGrid variant="panels">
          {operator && dashboard.pendingRequests.count > 0 ? (
            <PendingRequestsPanel pending={dashboard.pendingRequests} />
          ) : null}
          {operator ? (
            <Card
              as="section"
              size="sm"
              aria-labelledby="check-ins-heading"
              className="flex h-full flex-col gap-3"
            >
              <SectionHeading
                as="h2"
                id="check-ins-heading"
                className="text-subheading-lg md:text-subheading-lg"
              >
                Check-ins
              </SectionHeading>
              <StayList
                stays={dashboard.checkIns}
                showCheckOut={false}
                emptyText="No check-ins today."
              />
            </Card>
          ) : null}
          {operator ? (
            <Card
              as="section"
              size="sm"
              aria-labelledby="check-outs-heading"
              className="flex h-full flex-col gap-3"
            >
              <SectionHeading
                as="h2"
                id="check-outs-heading"
                className="text-subheading-lg md:text-subheading-lg"
              >
                Check-outs
              </SectionHeading>
              <StayList stays={dashboard.checkOuts} showCheckOut emptyText="No check-outs today." />
            </Card>
          ) : null}
          {seesCleanings ? (
            <Card size="sm" className="flex h-full flex-col gap-3">
              <div className="flex items-center justify-between gap-3">
                <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
                  Cleanings due
                </SectionHeading>
                <Link href="/cleaning" className={MORE_LINK_CLASS}>
                  All cleanings
                </Link>
              </div>
              <CleaningRows
                tasks={dashboard.cleaningsDue.items}
                emptyText="Nothing due by tomorrow."
              />
            </Card>
          ) : null}
          <Card size="sm" className="flex h-full flex-col gap-3">
            <div className="flex items-center justify-between gap-3">
              <SectionHeading as="h2" className="text-subheading-lg md:text-subheading-lg">
                Open tickets
              </SectionHeading>
              <Link href="/maintenance" className={MORE_LINK_CLASS}>
                All tickets
              </Link>
            </div>
            <TicketRows tickets={dashboard.openTickets.items} emptyText="No open tickets." />
          </Card>
        </FillGrid>
      </div>
    </>
  );
}
