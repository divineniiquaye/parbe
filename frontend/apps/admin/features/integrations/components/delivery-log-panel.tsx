import Link from "next/link";
import { Suspense } from "react";

import { ForbiddenState } from "@/features/shell";
import { ApiError } from "@/lib/api";
import { ButtonLink, EmptyState, SectionHeading } from "@superhost/ui";

import { LOG_SECTION_ID, type LogFilters, logHref } from "../delivery-log";
import { listNotificationLog } from "../queries";
import { LogDetail } from "./log-detail";
import { LogFilterForm } from "./log-filters";
import { LogList } from "./log-list";
import { LogSheet } from "./log-sheet";

// Constant element: react-perf (jsx-no-jsx-as-prop) flags JSX built inside the render.
const DETAIL_LOADING = (
  <div role="status" aria-busy="true" className="flex flex-col gap-4 p-6">
    <span className="sr-only">Loading message</span>
    <div className="h-8 w-2/3 rounded-btn-sm bg-mist" />
    <div className="h-48 rounded-card-sm bg-mist" />
  </div>
);

export async function DeliveryLogPanel({
  filters,
  log,
  timeZone,
  today,
}: {
  filters: LogFilters;
  log: string | null;
  timeZone: string;
  today: string;
}) {
  const page = await listNotificationLog(filters).catch((error: unknown) => {
    if (error instanceof ApiError) return error;
    throw error;
  });
  if (page instanceof ApiError) return <LogFailure error={page} />;
  // Siblings need distinct keys: the filter form and the list are remounted by the same filters, so each key says which.
  const filterKey = JSON.stringify(filters);

  return (
    <section
      id={LOG_SECTION_ID}
      aria-labelledby="log-heading"
      className="flex min-w-0 scroll-mt-24 flex-col gap-4 md:scroll-mt-6"
    >
      <SectionHeading as="h2" id="log-heading" className="text-subheading-lg md:text-subheading-lg">
        Delivery log
      </SectionHeading>
      <LogFilterForm key={`form:${filterKey}`} filters={filters} today={today} />
      {page.data.length === 0 ? (
        <EmptyState label="No messages yet">No messages yet.</EmptyState>
      ) : (
        <LogList key={`list:${filterKey}`} filters={filters} initial={page} timeZone={timeZone} />
      )}
      {log ? (
        <LogSheet closeHref={logHref(filters)}>
          <Suspense key={log} fallback={DETAIL_LOADING}>
            <LogDetail id={log} timeZone={timeZone} />
          </Suspense>
        </LogSheet>
      ) : null}
    </section>
  );
}

// Constant element: react-perf (jsx-no-jsx-as-prop) flags JSX built inside the render.
const TRY_AGAIN = (
  <ButtonLink as={Link} href={logHref({})} variant="ghost" size="sm">
    Try again
  </ButtonLink>
);

function LogFailure({ error }: { error: ApiError }) {
  if (error.status === 403) return <ForbiddenState what="the delivery log" />;
  return (
    <div role="alert">
      <EmptyState label="Not loaded" action={TRY_AGAIN}>
        The delivery log did not load. The routing and the providers are not affected.
      </EmptyState>
    </div>
  );
}
