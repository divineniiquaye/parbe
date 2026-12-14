"use client";

import Link from "next/link";
import { useCallback, useState } from "react";

import { formatInstant } from "@/lib/dates";
import { Button, MonoLabel, Table, TCell, THead, TRow } from "@superhost/ui";
import type { NotificationLogEntry, Page } from "@superhost/validation";

import { loadMoreLogAction } from "../actions";
import {
  CHANNEL_LABEL,
  logDetailHref,
  type LogFilters,
  PROVIDER_LABEL,
  recipientText,
} from "../delivery-log";
import { NotificationStatusPill, ViaTag } from "./notification-pills";

export function LogList({
  filters,
  initial,
  timeZone,
}: {
  filters: LogFilters;
  initial: Page<NotificationLogEntry>;
  timeZone: string;
}) {
  const [entries, setEntries] = useState(initial.data);
  const [cursor, setCursor] = useState(initial.nextCursor);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadMore = useCallback(async () => {
    if (!cursor) return;
    setPending(true);
    setError(null);
    const result = await loadMoreLogAction(filters, cursor);
    setPending(false);
    if (result.ok) {
      setEntries((previous) => [...previous, ...result.data.data]);
      setCursor(result.data.nextCursor);
    } else {
      setError(result.error);
    }
  }, [cursor, filters]);

  return (
    <div className="flex min-w-0 flex-col gap-4">
      <Table label="Delivery log">
        <THead>
          <TRow>
            <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
              Time
            </TCell>
            <TCell header className="xl:w-[30%]">
              Message
            </TCell>
            <TCell header className="hidden xl:table-cell xl:w-[1%] xl:whitespace-nowrap">
              Channel
            </TCell>
            <TCell header className="hidden xl:table-cell xl:w-[1%] xl:whitespace-nowrap">
              Provider
            </TCell>
            <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
              Status
            </TCell>
            <TCell header className="xl:w-[1%] xl:whitespace-nowrap">
              Attempts
            </TCell>
            <TCell header>
              <span className="sr-only">Details</span>
            </TCell>
          </TRow>
        </THead>
        <tbody>
          {entries.map((entry) => (
            <LogRow key={entry.id} entry={entry} filters={filters} timeZone={timeZone} />
          ))}
        </tbody>
      </Table>

      {error ? (
        <p role="alert" className="m-0 font-sans text-body-sm text-danger">
          {error}
        </p>
      ) : null}
      {cursor ? (
        <div className="flex justify-end">
          <Button variant="ghost" size="sm" loading={pending} onClick={loadMore}>
            Load more
          </Button>
        </div>
      ) : null}
    </div>
  );
}

function LogRow({
  entry,
  filters,
  timeZone,
}: {
  entry: NotificationLogEntry;
  filters: LogFilters;
  timeZone: string;
}) {
  const href = logDetailHref(filters, entry.id);
  const time = formatInstant(entry.createdAt, timeZone);
  return (
    <TRow className="relative">
      <TCell label="Time" className="font-mono max-xl:order-3 xl:w-[1%] xl:whitespace-nowrap">
        {time}
      </TCell>
      <TCell
        label="Message"
        className="max-xl:order-1 max-xl:border-b max-xl:border-mortar max-xl:pb-3 xl:min-w-56"
      >
        <MonoLabel className="block text-ink">{entry.event ?? entry.template}</MonoLabel>
        <span className="block break-all font-mono text-body-sm text-slate">
          {recipientText(entry.recipient)}
        </span>
        {/* Below xl the Channel and Provider columns are hidden, so both show here. */}
        <MonoLabel className="xl:hidden">
          {CHANNEL_LABEL[entry.channel]} · {PROVIDER_LABEL[entry.provider]}
          {entry.test ? " · Test" : ""}
        </MonoLabel>
      </TCell>
      <TCell
        label="Channel"
        className="hidden max-xl:hidden xl:table-cell xl:w-[1%] xl:whitespace-nowrap"
      >
        <MonoLabel className="text-ink">{CHANNEL_LABEL[entry.channel]}</MonoLabel>
      </TCell>
      <TCell
        label="Provider"
        className="hidden max-xl:hidden xl:table-cell xl:w-[1%] xl:whitespace-nowrap"
      >
        <span className="font-sans text-body-sm text-ink">
          {PROVIDER_LABEL[entry.provider]}
          {entry.test ? " · Test" : ""}
        </span>
      </TCell>
      <TCell label="Status" className="max-xl:order-2 xl:w-[1%] xl:whitespace-nowrap">
        <span className="flex flex-wrap items-center gap-2">
          <NotificationStatusPill status={entry.status} />
          {entry.deliveredVia ? <ViaTag via={entry.deliveredVia} /> : null}
        </span>
      </TCell>
      <TCell label="Attempts" className="max-xl:order-4 font-mono xl:w-[1%]">
        {entry.attemptCount}
      </TCell>
      <TCell className="max-xl:order-5 xl:w-[1%] xl:whitespace-nowrap">
        {/* The link covers its row, so a click anywhere on the row opens the message. */}
        <Link
          href={href}
          scroll={false}
          className="inline-flex min-h-11 items-center font-sans text-body-sm font-medium text-ink underline underline-offset-4 after:absolute after:inset-0 after:content-['']"
        >
          Details
          <span className="sr-only">
            {" "}
            for {entry.event ?? entry.template} at {time}
          </span>
        </Link>
      </TCell>
    </TRow>
  );
}
