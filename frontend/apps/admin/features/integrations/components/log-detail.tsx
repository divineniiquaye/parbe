import { ApiError } from "@/lib/api";
import { formatInstant } from "@/lib/dates";
import { formatMoney } from "@/lib/money";
import { cn, MonoLabel } from "@superhost/ui";
import type { NotificationAttempt, NotificationLogDetail } from "@superhost/validation";

import { PROVIDER_LABEL, recipientText, SOURCE_LABEL, templateLabel } from "../delivery-log";
import { getNotificationLogDetail } from "../queries";
import { NotificationStatusPill, ViaTag } from "./notification-pills";

const ABSENT = "—";

export async function LogDetail({ id, timeZone }: { id: string; timeZone: string }) {
  const detail = await getNotificationLogDetail(id).catch((error: unknown) => {
    if (error instanceof ApiError) return error;
    throw error;
  });
  if (detail instanceof ApiError) {
    return (
      <p role="alert" className="m-0 p-6 font-sans text-body-sm text-danger">
        {detail.status === 404
          ? "That message is not in this log."
          : "The message did not load. Close this and try again."}
      </p>
    );
  }
  return <Details detail={detail} timeZone={timeZone} />;
}

function Details({ detail, timeZone }: { detail: NotificationLogDetail; timeZone: string }) {
  return (
    <div className="flex min-w-0 flex-col gap-6 p-6">
      <header className="flex min-w-0 flex-col gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <NotificationStatusPill status={detail.status} />
          {detail.deliveredVia ? <ViaTag via={detail.deliveredVia} /> : null}
        </div>
        <p className="m-0 break-all font-mono text-body-sm text-ink">
          {recipientText(detail.recipient)}
        </p>
        <MonoLabel>
          {detail.event ?? templateLabel(detail.template)} ·{" "}
          {formatInstant(detail.createdAt, timeZone)}
        </MonoLabel>
      </header>
      {detail.attempts.length === 0 ? (
        <p className="m-0 font-sans text-body-sm text-slate">{ABSENT}</p>
      ) : (
        detail.attempts.map((attempt) => (
          <AttemptBlock key={attempt.seq} attempt={attempt} timeZone={timeZone} />
        ))
      )}
    </div>
  );
}

function AttemptBlock({ attempt, timeZone }: { attempt: NotificationAttempt; timeZone: string }) {
  const headingId = `attempt-${attempt.seq}`;
  return (
    <section
      aria-labelledby={headingId}
      className="flex min-w-0 flex-col gap-4 rounded-card-sm border border-mortar bg-paper p-4"
    >
      <h3 id={headingId} className="m-0 font-sans text-body font-semibold text-ink">
        Attempt {attempt.seq} · {PROVIDER_LABEL[attempt.provider]}
      </h3>
      <dl className="m-0 grid min-w-0 grid-cols-[7.5rem_minmax(0,1fr)] gap-x-4 gap-y-2 font-sans text-body-sm">
        <dt className="text-slate">Message id</dt>
        <dd className="m-0 min-w-0 break-all font-mono text-ink">
          {attempt.providerMessageId ?? ABSENT}
        </dd>
        <dt className="text-slate">Sent to network</dt>
        <dd className="m-0 text-ink">
          {attempt.sentAt ? formatInstant(attempt.sentAt, timeZone) : ABSENT}
        </dd>
        <dt className="text-slate">Delivered</dt>
        <dd className="m-0 text-ink">
          {attempt.deliveredAt ? formatInstant(attempt.deliveredAt, timeZone) : ABSENT}
        </dd>
        <dt className="text-slate">Segments</dt>
        <dd className="m-0 font-mono text-ink">{attempt.segments ?? ABSENT}</dd>
        <dt className="text-slate">Encoding</dt>
        <dd className="m-0 font-mono text-ink">{attempt.encoding ?? ABSENT}</dd>
        <dt className="text-slate">Cost</dt>
        <dd className="m-0 font-mono text-ink">
          {attempt.cost ? formatMoney(attempt.cost.amountMinor, attempt.cost.currency) : ABSENT}
        </dd>
        <dt className="text-slate">Refunded</dt>
        <dd className="m-0 text-ink">
          {attempt.refunded === null ? ABSENT : attempt.refunded ? "Yes" : "No"}
        </dd>
        <dt className="text-slate">Error</dt>
        <dd className="m-0 min-w-0 break-words text-ink">
          {attempt.errorCode ? <span className="font-mono">{attempt.errorCode}</span> : null}
          {attempt.errorCode && attempt.error ? " " : null}
          {attempt.error ?? (attempt.errorCode ? null : ABSENT)}
        </dd>
      </dl>
      {attempt.events.length > 0 ? (
        <ol
          aria-label={`Status history of attempt ${attempt.seq}`}
          className="m-0 flex list-none flex-col gap-4 p-0"
        >
          {attempt.events.map((event) => (
            <li
              key={`${event.source}-${event.status}-${event.occurredAt}`}
              className="flex min-w-0 items-start gap-3"
            >
              <span
                aria-hidden="true"
                className={cn(
                  "mt-1.5 size-2.5 shrink-0 rounded-full",
                  event.applied ? "bg-ink" : "bg-mortar",
                )}
              />
              <span className="sr-only">{event.applied ? "Applied" : "Not applied"}</span>
              <div className="flex min-w-0 flex-col gap-1">
                <div className="flex flex-wrap items-center gap-2">
                  <NotificationStatusPill status={event.status} />
                  <MonoLabel>{SOURCE_LABEL[event.source]}</MonoLabel>
                </div>
                <span className="font-mono text-caption text-slate">
                  {formatInstant(event.occurredAt, timeZone)}
                </span>
              </div>
            </li>
          ))}
        </ol>
      ) : null}
    </section>
  );
}
